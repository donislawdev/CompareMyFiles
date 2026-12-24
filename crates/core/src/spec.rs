//! What a person can say about a comparison.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{Allowed, Notation};

/// The settings of a comparison. The window, the page and the console fill in this one type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompareSpec {
    pub rows: RowsBy,
    /// Columns that are one although their names differ: the name in the first file and the
    /// name in the second one.
    pub same_columns: Vec<[String; 2]>,
    /// Columns that are left out. A name counts in each file that has such a column.
    pub ignored_columns: Vec<String>,
    pub notation: Notation,
    pub allowed: Allowed,
}

/// What says which rows belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowsBy {
    /// Names of the columns that say it together. Without any the program chooses one column
    /// itself.
    Key(Vec<String>),
    /// The order in which the rows stand in both files.
    Order,
}

impl Default for RowsBy {
    fn default() -> Self {
        Self::Key(Vec::new())
    }
}

impl RowsBy {
    /// The names of the key, as far as somebody gave them.
    #[must_use]
    pub fn key(&self) -> &[String] {
        match self {
            Self::Key(names) => names,
            Self::Order => &[],
        }
    }
}
