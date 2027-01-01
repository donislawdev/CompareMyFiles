//! The longest text of a column in each file, to see whether its texts were cut off.

use crate::table::PairedColumn;
use crate::{Side, Step};

pub struct Longest {
    found: [Length; 2],
    /// Only the texts of these files are looked at.
    sides: [bool; 2],
    row: usize,
}

/// The longest texts of one file.
#[derive(Clone, Copy, Default)]
pub struct Length {
    pub characters: u32,
    /// How many texts have so many characters.
    pub texts: u32,
}

impl Longest {
    pub fn of(sides: [bool; 2]) -> Self {
        Self {
            found: [Length::default(); 2],
            sides,
            row: 0,
        }
    }

    /// Looks at about this many cells.
    pub fn step(&mut self, column: PairedColumn, cells: usize) -> Step {
        let from = self.row;
        self.row = from.saturating_add(cells);
        let mut is_done = true;
        for side in Side::BOTH {
            if !self.sides[side.index()] {
                continue;
            }
            let rows = column.rows(side);
            let longest = &mut self.found[side.index()];
            for row in from..self.row.min(rows) {
                longest.add(column.text(side, row));
            }
            is_done &= self.row >= rows;
        }
        if is_done { Step::Done } else { Step::More }
    }

    pub const fn finish(&self) -> [Length; 2] {
        self.found
    }
}

impl Length {
    fn add(&mut self, text: &str) {
        // A text never has more characters than bytes.
        if text.len() < self.characters as usize {
            return;
        }
        let characters = length(text);
        if characters > self.characters {
            *self = Self {
                characters,
                texts: 0,
            };
        }
        self.texts += u32::from(characters == self.characters);
    }
}

/// Characters of one text. A column holds less than 4 GB, so the number always fits.
pub fn length(text: &str) -> u32 {
    let characters = if text.is_ascii() {
        text.len()
    } else {
        text.chars().count()
    };
    u32::try_from(characters).unwrap_or(u32::MAX)
}
