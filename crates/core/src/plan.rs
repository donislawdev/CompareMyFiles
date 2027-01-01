//! What will be compared with what, decided before anything is compared.

use alloc::vec;
use alloc::vec::Vec;

use crate::reason::ReasonSet;
use crate::{Allowed, Cell, ColumnPair, CompareSpec, Notation, Side, Table};

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// Empty for rows matched by their order, and for two files with the same bytes, where every
    /// row has itself.
    pub key: Vec<ColumnPair>,
    pub by: MatchedBy,
    /// Columns whose values are compared, without the key.
    pub compared: Vec<ColumnPair>,
    /// Columns only one of the files has, for each file.
    pub alone: [Vec<usize>; 2],
    /// Columns the person left out, for each file. They are no difference.
    pub ignored: [Vec<usize>; 2],
    pub notation: Notation,
    pub allowed: Allowed,
}

/// What the rows are matched by, and who decided about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchedBy {
    /// The key somebody gave.
    GivenKey,
    /// Nobody gave the key, so the program chose it.
    ChosenKey,
    /// Two lists are compared, and the key is the only column they have.
    Item,
    /// The order of the rows. There is no key.
    Order,
}

/// A row of one of the files.
pub type Place = (Side, usize);

/// Two tables and the plan of comparing them, which every step needs together.
#[derive(Clone, Copy)]
pub struct Sides<'a> {
    pub first: &'a Table,
    pub second: &'a Table,
    pub plan: &'a Plan,
}

impl<'a> Sides<'a> {
    #[must_use]
    pub const fn table(self, side: Side) -> &'a Table {
        match side {
            Side::First => self.first,
            Side::Second => self.second,
        }
    }

    /// The cells of one row in these columns.
    pub(crate) fn cells(
        self,
        columns: &'a [ColumnPair],
        side: Side,
        row: usize,
    ) -> impl Iterator<Item = Cell<'a>> {
        let table = self.table(side);
        columns
            .iter()
            .map(move |pair| table.cell(pair.of(side), row))
    }

    /// The same without what the file says about the cells.
    pub(crate) fn texts(
        self,
        columns: &'a [ColumnPair],
        side: Side,
        row: usize,
    ) -> impl Iterator<Item = &'a str> {
        let table = self.table(side);
        columns
            .iter()
            .map(move |pair| table.text(pair.of(side), row))
    }

    /// Whether nothing in this row says where it belongs.
    pub(crate) fn has_no_key(self, (side, row): Place) -> bool {
        let mut texts = self.texts(&self.plan.key, side, row);
        texts.all(|text| text.trim().is_empty())
    }
}

impl Plan {
    /// The plan for two lists, each in its only column.
    #[must_use]
    pub fn of_lists(columns: ColumnPair, spec: &CompareSpec) -> Self {
        Self {
            notation: spec.notation,
            allowed: Allowed {
                case: true,
                ..spec.allowed.clone()
            },
            by: MatchedBy::Item,
            ..Self::by_key_alone(columns)
        }
    }

    /// Whether two lists are compared, and not two tables.
    #[must_use]
    pub fn is_list(&self) -> bool {
        self.by == MatchedBy::Item
    }

    /// Differences between two texts that do not make them two values.
    pub(crate) fn ignored(&self) -> ReasonSet {
        if self.notation.exact {
            ReasonSet::EMPTY
        } else {
            self.allowed.ignored()
        }
    }

    /// A plan for counting how many rows one column pairs.
    pub(crate) fn by_key_alone(key: ColumnPair) -> Self {
        Self {
            key: vec![key],
            by: MatchedBy::ChosenKey,
            compared: Vec::new(),
            alone: [Vec::new(), Vec::new()],
            ignored: [Vec::new(), Vec::new()],
            notation: Notation::default(),
            allowed: Allowed::default(),
        }
    }
}
