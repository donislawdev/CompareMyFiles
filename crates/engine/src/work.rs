//! A comparison from the settings to the result, in steps that can be stopped between.

use compare_core::{
    CompareSpec, Comparer, Differences, KeyGuess, KeySearch, Ledger, Matcher, Matches, Plan,
    PlanProblem, Planner, Renamed, RenamedSearch, Side, Sides, Step, Table, Unbalanced,
};

use crate::File;

/// One step is a few hundredths of a second, so a window answers in between.
const ROWS_IN_STEP: usize = 100_000;
const CELLS_IN_STEP: usize = 1_000_000;
/// When not even one row in this many finds a partner, the key the person gave is doubtful.
const FEW: usize = 10;

/// Two files that were read. They can be compared again with other settings.
#[derive(Debug)]
pub struct Comparison {
    pub first: File,
    pub second: File,
    /// Both files have the same bytes. Only the one who loaded them can tell.
    pub identical: bool,
}

/// A comparison under way.
pub struct Work {
    stage: Stage,
    better_key: Option<KeyGuess>,
}

enum Stage {
    Planning(Box<Planner>),
    Matching(Plan, Box<Matcher>),
    /// Almost no row has a partner, so another key is looked for, only to tell the person.
    Doubting(Plan, Matches, Box<KeySearch>),
    Comparing(Plan, Matches, Comparer),
    Renaming(Plan, Matches, Differences, RenamedSearch),
}

#[derive(Debug)]
pub struct Outcome {
    pub plan: Plan,
    pub matches: Matches,
    pub differences: Differences,
    pub ledger: Ledger,
    /// Columns with different names that look like one, with exact counts.
    pub renamed: Vec<Renamed>,
    /// A key that would do, when the one the person gave leads almost nowhere.
    pub better_key: Option<KeyGuess>,
}

impl Outcome {
    /// Whether the files differ in anything. A column only one of them has is a difference.
    #[must_use]
    pub fn differs(&self) -> bool {
        self.ledger.changed > 0
            || self.ledger.files.iter().any(|file| file.alone > 0)
            || self.plan.alone.iter().any(|columns| !columns.is_empty())
    }
}

pub enum Progress {
    More(Work),
    Done(Outcome),
}

/// Why there is no result.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// Every reason why the settings do not fit the files.
    Settings(Vec<PlanProblem>),
    /// A mistake of this program.
    Unbalanced(Unbalanced),
}

impl Comparison {
    /// # Errors
    /// Every reason why these settings do not fit these files, as far as names can tell.
    pub fn start(&self, spec: &CompareSpec) -> Result<Work, Vec<PlanProblem>> {
        let planner = Planner::new(self.tables(), spec, self.identical)?;
        Ok(Work {
            stage: Stage::Planning(Box::new(planner)),
            better_key: None,
        })
    }

    /// Does a piece of the work. The result comes with the last one.
    ///
    /// # Errors
    /// The reason why there will be no result.
    pub fn step(&self, work: Work) -> Result<Progress, Stop> {
        let tables = self.tables();
        let mut better_key = work.better_key;
        let stage = match work.stage {
            Stage::Planning(mut planner) => match planner.step(tables, ROWS_IN_STEP) {
                Step::More => Stage::Planning(planner),
                Step::Done => self.planned(planner.finish().map_err(Stop::Settings)?),
            },
            Stage::Matching(plan, mut matcher) => {
                match matcher.step(self.sides(&plan), ROWS_IN_STEP) {
                    Step::More => Stage::Matching(plan, matcher),
                    Step::Done => self.matched(plan, matcher.finish()),
                }
            }
            Stage::Doubting(plan, matches, mut search) => match search.step(tables, ROWS_IN_STEP) {
                Step::More => Stage::Doubting(plan, matches, search),
                Step::Done => {
                    better_key = search.finish().ok();
                    self.comparing(plan, matches)
                }
            },
            Stage::Comparing(plan, matches, mut comparer) => {
                match comparer.step(self.sides(&plan), &matches, CELLS_IN_STEP) {
                    Step::More => Stage::Comparing(plan, matches, comparer),
                    Step::Done => {
                        let search = RenamedSearch::new(tables, &plan, &matches);
                        Stage::Renaming(plan, matches, comparer.finish(), search)
                    }
                }
            }
            Stage::Renaming(plan, matches, differences, mut search) => {
                if search.step(tables, &matches, CELLS_IN_STEP) == Step::Done {
                    let ledger = Ledger::new(self.sides(&plan), &matches, &differences)
                        .map_err(Stop::Unbalanced)?;
                    return Ok(Progress::Done(Outcome {
                        plan,
                        matches,
                        differences,
                        ledger,
                        renamed: search.finish(),
                        better_key,
                    }));
                }
                Stage::Renaming(plan, matches, differences, search)
            }
        };
        Ok(Progress::More(Work { stage, better_key }))
    }

    fn planned(&self, plan: Plan) -> Stage {
        if self.identical {
            return self.comparing(plan, Matches::identical(self.first.table.rows()));
        }
        let matcher = Box::new(Matcher::new(self.sides(&plan)));
        Stage::Matching(plan, matcher)
    }

    fn matched(&self, plan: Plan, matches: Matches) -> Stage {
        let tables = self.tables();
        let [first, second] = tables.map(Table::rows);
        let paired = first - matches.alone(Side::First).len();
        if plan.key_is_chosen || paired >= first.min(second).div_ceil(FEW) {
            return self.comparing(plan, matches);
        }
        let mut pairs = plan.key.clone();
        pairs.extend(&plan.compared);
        pairs.sort_unstable_by_key(|pair| pair.first);
        let search = Box::new(KeySearch::new(tables, pairs.clone(), &pairs));
        Stage::Doubting(plan, matches, search)
    }

    fn comparing(&self, plan: Plan, matches: Matches) -> Stage {
        let comparer = Comparer::new(self.sides(&plan));
        Stage::Comparing(plan, matches, comparer)
    }

    const fn tables(&self) -> [&Table; 2] {
        [&self.first.table, &self.second.table]
    }

    const fn sides<'a>(&'a self, plan: &'a Plan) -> Sides<'a> {
        Sides {
            first: &self.first.table,
            second: &self.second.table,
            plan,
        }
    }
}
