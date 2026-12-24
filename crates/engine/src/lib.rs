//! The contract the window, the page and the command line talk to.
//!
//! The engine puts the steps together and can be stopped between them: the one who asked
//! simply does not ask for the next step. It knows neither a screen nor an argument, and it
//! returns codes and numbers, never sentences.

mod comparing;
mod outcome;
mod pairing;
mod task;
mod work;

pub use compare_core::{
    Allowed, Cause, ColumnPair, CompareSpec, Count, DateOrder, DecimalSign, Detail, Distance,
    InOrder, Items, KeyGuess, Kind, Ledger, Lines, MatchedBy, Matches, NearKey, Notation, Note,
    Plan, PlanProblem, ReadProblem, Reason, Reasons, Renamed, Repeated, RowState, RowsBy, Side,
    Step, Table, Unbalanced, Unclear, ValueKind, is_hidden, is_same_name,
};
pub use compare_formats::{Encoding, Header, InputSpec, Layout, can_separate};
use compare_formats::{Reader, Survey};
pub use outcome::{Outcome, Refusal, Stop};
pub use work::{Comparison, Progress, Work};

/// The version of the program, the same in the window, on the page and in the console.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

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
