//! The longest text of a column in each file, to see whether its texts were cut off.

use crate::table::PairedColumn;
use crate::{Side, Step};

#[derive(Default)]
pub struct Longest {
    /// In characters.
    lengths: [u32; 2],
    row: usize,
}

impl Longest {
    /// Looks at about this many cells.
    pub fn step(&mut self, column: PairedColumn, cells: usize) -> Step {
        let from = self.row;
        self.row = from.saturating_add(cells);
        let mut is_done = true;
        for side in Side::BOTH {
            let rows = column.rows(side);
            let longest = &mut self.lengths[side.index()];
            for row in from..self.row.min(rows) {
                let text = column.cell(side, row);
                // A text never has more characters than bytes.
                if text.len() > *longest as usize {
                    *longest = length(text).max(*longest);
                }
            }
            is_done &= self.row >= rows;
        }
        if is_done { Step::Done } else { Step::More }
    }

    pub const fn finish(&self) -> [u32; 2] {
        self.lengths
    }
}

/// Characters of one text. A column holds less than 4 GB, so the number always fits.
pub fn length(text: &str) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX)
}
