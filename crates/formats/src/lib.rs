//! Turning the bytes of a file into a table and notes about what was unusual in it.
//!
//! A reader never decides what counts as a difference. It says what it saw.
//!
//! A file is looked at twice, piece by piece. [`Survey`] finds out what it is, and [`Reader`]
//! makes a table of it. So the whole file is known before a choice is made, and it is never
//! in memory next to its table.

mod csv;
mod encoding;
mod reader;
mod separator;
mod survey;
mod title;

pub use encoding::Encoding;
pub use reader::Reader;
pub use separator::can_separate;
pub use survey::Survey;

/// How to read one file. What is `None` is found out from the file. A mark at its start that names
/// an encoding is stronger than what was said here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputSpec {
    pub encoding: Option<Encoding>,
    pub separator: Option<u8>,
    pub header: Header,
    /// Every line is one item of a list, whatever signs are in it. The first one is an item too.
    pub is_list: bool,
}

/// Where the names of the columns are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Header {
    /// Nobody said it, so they are in the first row with a value.
    #[default]
    First,
    /// In the row that starts in this line, counted from 1. What is above is not data.
    In(u32),
    /// Nowhere. The first row is data like all the others.
    Absent,
}

/// How a file is read, whether somebody said so or it was found out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub encoding: Encoding,
    /// Nothing in the file says its encoding, so it was guessed from the letters.
    pub guessed: bool,
    /// `None` when every row is one value.
    pub separator: Option<u8>,
    pub header: Header,
    is_list: bool,
    /// Lines at the start that are not data: those above the header, and `sep=;`, which tells
    /// Excel the separator.
    skipped: u32,
    /// The line where a table seems to start, when it is not the first one.
    table_below: Option<u32>,
}
