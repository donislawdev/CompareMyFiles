//! The contract the window, the page and the command line talk to.
//!
//! The engine puts the steps together and can be stopped between them: the one who asked
//! simply does not ask for the next step. It knows neither a screen nor an argument, and it
//! returns codes and numbers, never sentences.

pub use compare_core::{
    CompareSpec, Count, Kind, Ledger, Matches, Note, Plan, PlanProblem, ReadProblem, Side, Step,
    Table, Unbalanced,
};
use compare_core::{Comparer, Differences, Matcher, Sides, make_plan};
use compare_formats::Reader;

/// The version of the program, the same in the window, on the page and in the console.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One step is a few hundredths of a second, so a window answers in between.
const BYTES_IN_STEP: usize = 4 << 20;
const ROWS_IN_STEP: usize = 100_000;
const CELLS_IN_STEP: usize = 1_000_000;

/// One file being read. It does not know that there is another one.
pub struct Reading {
    bytes: Vec<u8>,
    reader: Reader,
}

/// A file that was read.
#[derive(Debug)]
pub struct File {
    pub table: Table,
    pub notes: Vec<Note>,
}

impl Reading {
    /// # Errors
    /// The reason why the file cannot be read.
    pub fn new(bytes: Vec<u8>) -> Result<Self, ReadProblem> {
        let reader = Reader::new(&bytes)?;
        Ok(Self { bytes, reader })
    }

    /// # Errors
    /// The reason why the file cannot be read.
    pub fn step(&mut self) -> Result<Step, ReadProblem> {
        self.reader.step(&self.bytes, BYTES_IN_STEP)
    }

    /// # Errors
    /// The reason why the file cannot be read.
    pub fn finish(self) -> Result<File, ReadProblem> {
        drop(self.bytes);
        let (table, notes) = self.reader.finish()?;
        Ok(File { table, notes })
    }
}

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
    plan: Plan,
    stage: Stage,
}

enum Stage {
    Matching(Box<Matcher>),
    Comparing(Matches, Comparer),
}

#[derive(Debug)]
pub struct Outcome {
    pub plan: Plan,
    pub matches: Matches,
    pub differences: Differences,
    pub ledger: Ledger,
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

impl Comparison {
    /// # Errors
    /// Every reason why these settings do not fit these files.
    pub fn plan(&self, spec: &CompareSpec) -> Result<Plan, Vec<PlanProblem>> {
        make_plan(&self.first.table, &self.second.table, spec)
    }

    #[must_use]
    pub fn start(&self, plan: Plan) -> Work {
        let sides = self.sides(&plan);
        let stage = if self.identical {
            let matches = Matches::identical(self.first.table.rows());
            Stage::Comparing(matches, Comparer::new(sides))
        } else {
            Stage::Matching(Box::new(Matcher::new(sides)))
        };
        Work { plan, stage }
    }

    /// Does a piece of the work. The result comes with the last one.
    ///
    /// # Errors
    /// `Unbalanced` when the sums do not agree, which is a mistake of this program.
    pub fn step(&self, mut work: Work) -> Result<Progress, Unbalanced> {
        let sides = self.sides(&work.plan);
        work.stage = match work.stage {
            Stage::Matching(mut matcher) => match matcher.step(sides, ROWS_IN_STEP) {
                Step::More => Stage::Matching(matcher),
                Step::Done => Stage::Comparing(matcher.finish(), Comparer::new(sides)),
            },
            Stage::Comparing(matches, mut comparer) => {
                if comparer.step(sides, &matches, CELLS_IN_STEP) == Step::Done {
                    let differences = comparer.finish();
                    let ledger = Ledger::new(sides, &matches, &differences)?;
                    let plan = work.plan;
                    return Ok(Progress::Done(Outcome {
                        plan,
                        matches,
                        differences,
                        ledger,
                    }));
                }
                Stage::Comparing(matches, comparer)
            }
        };
        Ok(Progress::More(work))
    }

    fn sides<'a>(&'a self, plan: &'a Plan) -> Sides<'a> {
        Sides {
            first: &self.first.table,
            second: &self.second.table,
            plan,
        }
    }
}

pub enum Progress {
    More(Work),
    Done(Outcome),
}
