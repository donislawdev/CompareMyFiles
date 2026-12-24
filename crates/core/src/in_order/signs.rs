//! One number for each row, so that rows are compared without reading them again.

use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

use crate::outline::outline;
use crate::sample::hash;
use crate::{ColumnPair, Side, Sides};

/// When two cells of a column are the same for the sign of their rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Their texts are the same.
    Texts,
    /// Their values are, whatever way they are written.
    Values,
}

/// Two rows with one sign only may belong together. Their cells are compared later, so a chance
/// that two signs are the same by accident does not make a wrong result.
pub struct Signs {
    /// The columns that count, and how each of them is looked at.
    pub by: Vec<(ColumnPair, Look)>,
    of: [Vec<u64>; 2],
}

impl Signs {
    pub fn new(rows: [usize; 2], by: Vec<(ColumnPair, Look)>) -> Self {
        let of = rows.map(|rows| vec![0; rows]);
        Self { by, of }
    }

    pub fn read(&mut self, sides: Sides, side: Side, rows: Range<usize>) {
        let table = sides.table(side);
        let signs = &mut self.of[side.index()][rows.clone()];
        signs.fill(0);
        for (pair, look) in &self.by {
            for (row, sign) in rows.clone().zip(signs.iter_mut()) {
                let cell = table.cell(pair.of(side), row);
                let of_cell = match look {
                    Look::Texts => hash(cell.text),
                    Look::Values => outline(sides.plan, cell),
                };
                *sign = hash(&(*sign, of_cell));
            }
        }
    }

    pub fn rows(&self, side: Side) -> usize {
        self.of[side.index()].len()
    }

    pub fn are_same(&self, first: usize, second: usize) -> bool {
        self.of[0][first] == self.of[1][second]
    }

    /// The sign of this row together with the next ones, `run` of them in all.
    pub fn of(&self, side: usize, row: usize, run: usize) -> u64 {
        let signs = &self.of[side];
        if run == 1 {
            signs[row]
        } else {
            hash(&signs[row..row + run])
        }
    }
}
