//! Which pairs of rows differ.

use alloc::vec;
use alloc::vec::Vec;

use crate::{Matches, Sides, Step};

/// Compares column after column, because the values of a column lie next to each other.
pub struct Comparer {
    changed: Vec<bool>,
    column: usize,
    row: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Differences {
    changed: Vec<bool>,
}

impl Differences {
    /// Whether this row of the first file has a partner with another value somewhere.
    #[must_use]
    pub fn is_changed(&self, first: usize) -> bool {
        self.changed[first]
    }
}

impl Comparer {
    #[must_use]
    pub fn new(sides: Sides) -> Self {
        Self {
            changed: vec![false; sides.first.rows()],
            column: 0,
            row: 0,
        }
    }

    /// Compares at most this many cells.
    pub fn step(&mut self, sides: Sides, matches: &Matches, cells: usize) -> Step {
        let Some(pair) = sides.plan.compared.get(self.column) else {
            return Step::Done;
        };
        let rows = self.changed.len();
        let until = rows.min(self.row.saturating_add(cells));
        for row in self.row..until {
            if let Some(partner) = matches.partner(row)
                && sides.first.cell(pair.first, row) != sides.second.cell(pair.second, partner)
            {
                self.changed[row] = true;
            }
        }
        self.row = until;
        if until == rows {
            self.row = 0;
            self.column += 1;
        }
        Step::More
    }

    #[must_use]
    pub fn finish(self) -> Differences {
        Differences {
            changed: self.changed,
        }
    }
}
