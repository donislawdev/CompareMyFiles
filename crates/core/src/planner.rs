//! Making the plan: the settings of the person, and what the program has to find out itself.

use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use crate::columns::Columns;
use crate::plan::{MatchedBy, Plan};
use crate::spec::{CompareSpec, RowsBy};
use crate::{ColumnPair, KeyGuess, KeySearch, PlanProblem, Side, Step, Table};

/// Columns with different names that are tried together as the key. There can be a million such
/// pairs, so in a long table fewer are tried. The first columns go first.
const TRIED_PAIRS: usize = 1_000;
const TRIED_CELLS: usize = 100_000_000;

pub struct Planner {
    columns: Columns,
    stage: Stage,
}

enum Stage {
    /// The person gave the key, or the files are identical and need none.
    Given,
    /// The rows are matched by their order, so there is no key to look for.
    InOrder,
    Chosen(ColumnPair),
    /// Looking for the key among the columns both files have.
    Search(KeySearch),
    /// There is none. Looking among columns with different names, only to tell the person.
    OtherNames(Option<KeyGuess>, KeySearch),
    Nothing {
        best: Option<KeyGuess>,
        renamed: Option<ColumnPair>,
    },
}

impl Planner {
    /// # Errors
    /// Every reason why these settings do not fit these files, as far as names can tell.
    pub fn new(
        tables: [&Table; 2],
        spec: &CompareSpec,
        identical: bool,
    ) -> Result<Self, Vec<PlanProblem>> {
        let columns = Columns::new(tables, spec)?;
        let stage = if spec.rows == RowsBy::Order {
            Stage::InOrder
        } else if identical || !columns.key.is_empty() {
            Stage::Given
        } else {
            let candidates = columns.pairs.clone();
            Stage::Search(KeySearch::new(tables, candidates, &columns.pairs))
        };
        Ok(Self { columns, stage })
    }

    /// Handles about this many rows.
    pub fn step(&mut self, tables: [&Table; 2], rows: usize) -> Step {
        let (Stage::Search(search) | Stage::OtherNames(_, search)) = &mut self.stage else {
            return Step::Done;
        };
        if search.step(tables, rows) == Step::More {
            return Step::More;
        }
        self.stage = match mem::replace(&mut self.stage, Stage::Given) {
            Stage::Search(search) => match search.finish() {
                Ok(guess) => Stage::Chosen(guess.pair),
                Err(best) => {
                    let candidates = other_names(tables, &self.columns.alone);
                    let search = KeySearch::new(tables, candidates, &self.columns.pairs);
                    Stage::OtherNames(best, search)
                }
            },
            Stage::OtherNames(best, search) => Stage::Nothing {
                best,
                renamed: search.finish().ok().map(|guess| guess.pair),
            },
            settled => settled,
        };
        Step::More
    }

    /// # Errors
    /// `NoKey` when the person has to say what the key is.
    pub fn finish(self) -> Result<Plan, Vec<PlanProblem>> {
        let given = self.columns.key.clone();
        match self.stage {
            Stage::Chosen(key) => Ok(self.columns.into_plan(vec![key], MatchedBy::ChosenKey)),
            Stage::InOrder => Ok(self.columns.into_plan(given, MatchedBy::Order)),
            Stage::Nothing { best, renamed } => Err(vec![PlanProblem::NoKey { best, renamed }]),
            Stage::Given | Stage::Search(_) | Stage::OtherNames(..) => {
                Ok(self.columns.into_plan(given, MatchedBy::GivenKey))
            }
        }
    }
}

/// Every column only the first file has with every one only the second file has. Those that
/// stand further to the left go first.
fn other_names(tables: [&Table; 2], alone: &[Vec<usize>; 2]) -> Vec<ColumnPair> {
    let rows = Side::BOTH.map(|side| tables[side.index()].rows());
    let [first, second] = alone;
    if rows.contains(&0) {
        return Vec::new();
    }
    let tried = (TRIED_CELLS / (rows[0] + rows[1])).clamp(1, TRIED_PAIRS);
    let steps = 0..first.len() + second.len();
    let pairs = steps.flat_map(|step| {
        let of_step = (0..=step).filter_map(move |i| first.get(i).zip(second.get(step - i)));
        of_step.map(|(&first, &second)| ColumnPair { first, second })
    });
    pairs.take(tried).collect()
}
