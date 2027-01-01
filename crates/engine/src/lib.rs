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
    Places, Plan, PlanProblem, ReadProblem, Reason, Reasons, Renamed, Repeated, RowState, RowsBy,
    Seen, Side, Step, Table, Unbalanced, Unclear, ValueKind, is_hidden, is_same_name,
};
pub use compare_formats::{
    Encoding, File, Form, Header, InputSpec, Layout, TextForm, can_separate,
};
use compare_formats::{Reader, Survey, What, Workbook};
pub use outcome::{Outcome, Refusal, Stop};
pub use work::{Comparison, Progress, Work};

/// The version of the program, the same in the window, on the page and in the console.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One file being read. It does not know that there is another one.
///
/// The one who has the bytes gives them in pieces, from the start of the file to its end, and
/// then says so. The first time the answer is to begin again, because a file is looked at
/// before it is read.
pub struct Reading {
    spec: InputSpec,
    pass: Pass,
}

enum Pass {
    Survey(Box<Survey>),
    Text(Box<Reader>),
    /// The bytes of a packed file, which can be opened only when all of them are here.
    Bytes(Vec<u8>),
    Workbook(Box<Workbook>),
}

pub enum Read {
    /// The same bytes are needed once more, from the start.
    Again(Reading),
    /// No more bytes are needed. The end is said again until the work is done, so that somebody can
    /// stop between.
    Working(Reading),
    Done(File),
}

impl Reading {
    #[must_use]
    pub fn new(spec: InputSpec) -> Self {
        let pass = Pass::Survey(Box::new(Survey::new(spec.clone())));
        Self { spec, pass }
    }

    /// Takes the next piece, cut anywhere. `Done` means that the rest up to the end of the file
    /// is not needed this time.
    ///
    /// # Errors
    /// The reason why the file cannot be read.
    pub fn take(&mut self, piece: &[u8]) -> Result<Step, ReadProblem> {
        match &mut self.pass {
            Pass::Survey(survey) => survey.take(piece),
            Pass::Text(reader) => reader.take(piece).map(|()| Step::More),
            Pass::Bytes(bytes) => {
                bytes.extend_from_slice(piece);
                Ok(Step::More)
            }
            Pass::Workbook(_) => Ok(Step::Done),
        }
    }

    /// Says that the file has ended.
    ///
    /// # Errors
    /// The reason why the file cannot be read.
    pub fn end(self) -> Result<Read, ReadProblem> {
        let Self { spec, pass } = self;
        let file = match pass {
            Pass::Survey(survey) => {
                let pass = match survey.finish()? {
                    What::Text(plan) => Pass::Text(Box::new(Reader::new(plan))),
                    What::Packed => Pass::Bytes(Vec::new()),
                };
                return Ok(Read::Again(Self { spec, pass }));
            }
            Pass::Text(reader) => reader.finish()?,
            Pass::Bytes(bytes) => {
                let workbook = Workbook::open(bytes, spec.clone())?;
                let pass = Pass::Workbook(Box::new(workbook));
                return Ok(Read::Working(Self { spec, pass }));
            }
            Pass::Workbook(mut workbook) => match workbook.step()? {
                Step::More => {
                    let pass = Pass::Workbook(workbook);
                    return Ok(Read::Working(Self { spec, pass }));
                }
                Step::Done => workbook.finish()?,
            },
        };
        Ok(Read::Done(file))
    }
}
