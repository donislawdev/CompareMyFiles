//! Turning the bytes of a file into a table and notes about what was unusual in it.
//!
//! A reader never decides what counts as a difference. It says what it saw.
//!
//! A text is looked at twice, piece by piece. [`Survey`] finds out what it is, and [`Reader`]
//! makes a table of it. So the whole file is known before a choice is made, and it is never
//! in memory next to its table.
//!
//! A workbook is a packed file with many parts, and the list of them stands at its end. [`Survey`]
//! knows it by its first signs, and [`Workbook`] keeps its bytes and unpacks them bit by bit.

mod csv;
mod encoding;
mod fault;
mod package;
mod reader;
mod separator;
mod survey;
mod table;
mod title;
mod xlsx;
mod xml;

use compare_core::{Note, Table};
pub use encoding::Encoding;
pub use reader::Reader;
pub use separator::can_separate;
pub use survey::{Survey, TextPlan, What};
pub use xlsx::Workbook;

/// How to read one file. What is `None` is found out from the file. A mark at its start that names
/// an encoding is stronger than what was said here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputSpec {
    /// Only a text has one, and a separator too.
    pub encoding: Option<Encoding>,
    pub separator: Option<u8>,
    /// Only a workbook has them.
    pub sheet: Option<String>,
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
    /// In the row that starts in this line of a text, or in this row of a sheet, counted from 1. What
    /// is above is not data.
    In(u32),
    /// Nowhere. The first row is data like all the others.
    Absent,
}

/// A file that was read.
#[derive(Debug)]
pub struct File {
    pub table: Table,
    pub notes: Vec<Note>,
    pub layout: Layout,
}

/// How a file is read, whether somebody said so or it was found out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub header: Header,
    pub form: Form,
}

/// What kind of a file it is, with what only this kind has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Form {
    Text(TextForm),
    Sheet { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextForm {
    pub encoding: Encoding,
    /// Nothing in the file says its encoding, so it was guessed from the letters.
    pub guessed: bool,
    /// `None` when every row is one value.
    pub separator: Option<u8>,
}
