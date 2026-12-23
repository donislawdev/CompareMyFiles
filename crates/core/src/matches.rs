//! Which rows belong together, and which are left without a partner.

use alloc::vec;
use alloc::vec::Vec;

use crate::Side;

/// No row. A table has fewer rows than this, because `cells.rs` limits its cells.
pub const NONE: u32 = u32::MAX;

/// Pairs of rows and everything that did not get into a pair.
#[derive(Debug, PartialEq, Eq)]
pub struct Matches {
    partner: Vec<u32>,
    alone: [Vec<u32>; 2],
    /// Rows with nothing in the key columns. They are among those without a pair.
    pub without_key: [usize; 2],
    /// Keys found in more than one row of a file.
    pub repeated_keys: [usize; 2],
}

impl Matches {
    /// Every row with itself, for two files with the same bytes.
    #[must_use]
    pub fn identical(rows: usize) -> Self {
        Self::new((0..rows).map(number).collect(), rows, [0; 2], [0; 2])
    }

    pub(crate) fn new(
        partner: Vec<u32>,
        second_rows: usize,
        without_key: [usize; 2],
        repeated_keys: [usize; 2],
    ) -> Self {
        let mut used = vec![false; second_rows];
        let mut alone = [Vec::new(), Vec::new()];
        for (row, &second) in partner.iter().enumerate() {
            match used.get_mut(second as usize) {
                Some(used) => *used = true,
                None => alone[0].push(number(row)),
            }
        }
        let unused = used.iter().enumerate().filter(|(_, used)| !**used);
        alone[1].extend(unused.map(|(row, _)| number(row)));
        Self {
            partner,
            alone,
            without_key,
            repeated_keys,
        }
    }

    /// The row of the second file that belongs to this row of the first one.
    #[must_use]
    pub fn partner(&self, first: usize) -> Option<usize> {
        let second = self.partner[first];
        (second != NONE).then_some(second as usize)
    }

    /// How many rows found a partner.
    #[must_use]
    pub fn pairs(&self) -> usize {
        self.partner.len() - self.alone[0].len()
    }

    /// Rows only this file has, in its order.
    #[must_use]
    pub fn alone(&self, side: Side) -> &[u32] {
        &self.alone[side.index()]
    }
}

/// Rows are counted in `usize` and kept in 4 bytes, which `cells.rs` makes enough.
pub fn number(row: usize) -> u32 {
    u32::try_from(row).unwrap_or(NONE)
}
