//! Rows with the same key, in both files.

use alloc::vec;
use alloc::vec::Vec;
use core::iter;

use crate::Side;

/// No row. A table has fewer rows than this, because `cells.rs` limits its cells.
pub const NONE: u32 = u32::MAX;

/// Rows are counted in `usize` and kept in 4 bytes, which `cells.rs` makes enough.
pub fn number(row: usize) -> u32 {
    u32::try_from(row).unwrap_or(NONE)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Groups {
    /// The first row of each group in each file.
    pub heads: Vec<[u32; 2]>,
    /// The next row with the same key, for each row of each file.
    pub next: [Vec<u32>; 2],
}

impl Groups {
    pub fn new(rows: [usize; 2]) -> Self {
        Self {
            heads: Vec::with_capacity(rows[1]),
            next: rows.map(|rows| vec![NONE; rows]),
        }
    }

    /// The rows of a group in one file, from the first one down.
    pub fn rows(&self, group: usize, side: Side) -> impl Iterator<Item = u32> {
        let is_row = |row: &u32| *row != NONE;
        let next = &self.next[side.index()];
        let head = Some(self.heads[group][side.index()]).filter(is_row);
        iter::successors(head, move |&row| Some(next[row as usize]).filter(is_row))
    }
}
