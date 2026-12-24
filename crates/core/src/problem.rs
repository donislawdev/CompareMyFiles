//! Everything the engine can say about files and settings. These are codes with numbers,
//! and the window and the console each turn them into sentences.

use alloc::string::String;
use alloc::vec::Vec;

use crate::pair::{ColumnPair, KeyGuess, Side};
use crate::value::ValueKind;

/// What a file turned out to be, judged by its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A ZIP archive, which is what XLSX and ODS files are too.
    Packed,
    /// The older Excel format, also used by other old Office files.
    OldExcel,
    Pdf,
    /// A web page or another file with tags. Many systems save one under the name of a table.
    Markup,
    /// Nothing a person could read in an editor.
    NotText,
}

/// Where in a file something was seen: how many times, and the first few lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines {
    pub count: u64,
    pub first: Vec<u32>,
    /// There are more lines than those in `first`.
    pub more: bool,
}

impl Lines {
    const NAMED: usize = 5;

    pub fn add(&mut self, line: u32) {
        self.count += 1;
        if self.first.last() == Some(&line) {
            return;
        }
        if self.first.len() < Self::NAMED {
            self.first.push(line);
        } else {
            self.more = true;
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Something unusual in a file that did not stop it from being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Rows without a single value. They take no part in the comparison.
    EmptyRows(Lines),
    /// Rows with fewer or more values than the first one, which is the header of most files.
    UnevenRows {
        shorter: u64,
        longer: u64,
        lines: Lines,
    },
    /// Places that mean nothing in the encoding of the file. Each is shown as U+FFFD.
    UnreadableCharacters(Lines),
    /// Values that go on after their closing quotation mark, as in `"5" pipe"`. Most often a
    /// mark inside the value was not written twice, and now it is missing from the value.
    TextAfterQuote(Lines),
    /// Columns with neither a name nor a value.
    EmptyColumns { count: usize },
    /// Columns with values and no name, now called by their letter. `first` is that name.
    NamelessColumns { count: usize, first: String },
    /// Names used by more than one column. The later ones got a number. `first` is one of them.
    RepeatedNames { count: usize, first: String },
    /// The first row looks like a title, and the names of the columns may be in this line.
    TitleAbove { line: u32 },
    /// The first row was taken for the names of the columns and has this value in it, so it may be
    /// data.
    DataInHeader { value: String },
}

/// Why a file cannot be read. A line is counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadProblem {
    /// No bytes, or nothing in them but empty rows.
    Empty,
    /// Two signs would both split the file into even rows, so only a person can tell.
    UnclearSeparator {
        first: u8,
        second: u8,
    },
    /// The quotation mark opened in this line is never closed.
    UnclosedQuote {
        line: u32,
    },
    /// Somebody said that the names of the columns are in this line, and no row with a value starts
    /// there. The next one starts in the other line, unless the file has no more of them.
    NoHeader {
        line: u32,
        next: Option<u32>,
    },
    /// More than a table in memory can hold. The limits are in `cells.rs`.
    TooLarge,
    Unsupported(Kind),
}

/// Values that can be read in two ways, when that changes the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unclear {
    pub pair: ColumnPair,
    pub kind: ValueKind,
    /// A row of each file that shows it.
    pub rows: [u32; 2],
    /// The files that somebody has to say it for.
    pub open: [bool; 2],
}

/// Why two files cannot be compared with these settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanProblem {
    /// No key was given, and no column is good enough to be chosen.
    NoKey {
        /// The best of them, when it leads any row to a partner.
        best: Option<KeyGuess>,
        /// Columns with different names that would do together.
        renamed: Option<ColumnPair>,
    },
    UnknownColumn {
        side: Side,
        name: String,
    },
    /// More than one column has this name, apart from letter case and outer spaces.
    UnclearColumn {
        side: Side,
        name: String,
    },
    /// The same column was given as a part of the key twice.
    RepeatedKey {
        name: String,
    },
    /// The same column was given two partners.
    RepeatedColumn {
        side: Side,
        name: String,
    },
    /// This name leads to two different columns, because one of them was given a partner with
    /// another name.
    UnclearKey {
        name: String,
    },
    /// The same column was left out and given as the key or as one of two names of a column.
    IgnoredColumn {
        name: String,
    },
    /// Every column that both files have was left out.
    NothingLeft,
    Unclear(Unclear),
    /// Rows are matched by their order, and no column is in both files, so there is nothing to
    /// compare.
    NothingInCommon,
    /// Words for an empty cell or a tolerance were given for two lists.
    OnlyForTables,
}
