//! The contract the window, the page and the command line talk to.
//!
//! The engine puts the steps together and can be stopped between them: the one who asked
//! simply does not ask for the next step. It knows neither a screen nor an argument, and it
//! returns codes and numbers, never sentences.

pub use compare_core::{
    CompareSpec, Count, Kind, Ledger, Lines, Matches, Note, Plan, PlanProblem, ReadProblem, Side,
    Step, Table, Unbalanced,
};
use compare_core::{Comparer, Differences, Matcher, Sides, make_plan};
pub use compare_formats::{Encoding, InputSpec, Layout, can_separate};
use compare_formats::{Reader, Survey};

/// The version of the program, the same in the window, on the page and in the console.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One step is a few hundredths of a second, so a window answers in between.
const ROWS_IN_STEP: usize = 100_000;
const CELLS_IN_STEP: usize = 1_000_000;

/// One file being read. It does not know that there is another one.
///
/// The one who has the bytes gives them in pieces, from the start of the file to its end, and
/// then says so. The first time the answer is to begin again, because a file is looked at
/// before it is read.
pub struct Reading(Pass);

enum Pass {
    Survey(Survey),
    Read(Box<Reader>, Layout),
}

pub enum Read {
    /// The same bytes are needed once more, from the start.
    Again(Reading),
    Done(File),
}

/// A file that was read.
#[derive(Debug)]
pub struct File {
    pub table: Table,
    pub notes: Vec<Note>,
    pub layout: Layout,
}

impl Reading {
    #[must_use]
    pub fn new(spec: InputSpec) -> Self {
        Self(Pass::Survey(Survey::new(spec)))
    }

    /// Takes the next piece, cut anywhere. `Done` means that the rest up to the end of the file
    /// is not needed this time.
    ///
    /// # Errors
    /// The reason why the file cannot be read.
    pub fn take(&mut self, piece: &[u8]) -> Result<Step, ReadProblem> {
        match &mut self.0 {
            Pass::Survey(survey) => survey.take(piece),
            Pass::Read(reader, _) => reader.take(piece).map(|()| Step::More),
        }
    }

    /// Says that the file has ended.
    ///
    /// # Errors
    /// The reason why the file cannot be read.
    pub fn end(self) -> Result<Read, ReadProblem> {
        match self.0 {
            Pass::Survey(survey) => {
                let layout = survey.finish()?;
                let reader = Box::new(Reader::new(layout));
                Ok(Read::Again(Self(Pass::Read(reader, layout))))
            }
            Pass::Read(reader, layout) => {
                let (table, notes) = reader.finish()?;
                Ok(Read::Done(File {
                    table,
                    notes,
                    layout,
                }))
            }
        }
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
