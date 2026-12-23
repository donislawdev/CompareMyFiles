//! The sums of a comparison, and the check that no row was lost on the way.

use crate::{Differences, Matches, RowState, Side, Sides};

/// What happened to the rows of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    /// Rows with a value, without the header.
    pub rows: u64,
    pub paired: u64,
    /// Rows only this file has.
    pub alone: u64,
    /// Rows without any value, which are not a part of `rows`.
    pub empty: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ledger {
    pub same: u64,
    /// Rows with the same values, some of them written in another way.
    pub rewritten: u64,
    pub changed: u64,
    pub files: [Count; 2],
}

/// Rows were lost or counted twice. This is a mistake of the program, so there is no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbalanced(pub Ledger);

impl Ledger {
    /// # Errors
    /// `Unbalanced` when the sums do not agree.
    pub fn new(
        sides: Sides,
        matches: &Matches,
        differences: &Differences,
    ) -> Result<Self, Unbalanced> {
        let paired = (0..sides.first.rows()).filter(|&row| matches.partner(row).is_some());
        let (mut same, mut rewritten, mut changed) = (0, 0, 0);
        for row in paired {
            match differences.of(row) {
                RowState::Same => same += 1,
                RowState::Rewritten => rewritten += 1,
                RowState::Changed => changed += 1,
            }
        }
        let files = Side::BOTH.map(|side| {
            let table = sides.table(side);
            Count {
                rows: table.rows() as u64,
                paired: same + rewritten + changed,
                alone: matches.alone(side).len() as u64,
                empty: table.empty_rows().count,
            }
        });
        Self {
            same,
            rewritten,
            changed,
            files,
        }
        .checked()
    }

    fn checked(self) -> Result<Self, Unbalanced> {
        let agrees = |file: &Count| file.rows == file.paired + file.alone;
        if self.files.iter().all(agrees) {
            Ok(self)
        } else {
            Err(Unbalanced(self))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_row_gives_no_result() {
        let count = |rows, alone| Count {
            rows,
            paired: 5,
            alone,
            empty: 1,
        };
        let ledger = |second| Ledger {
            same: 2,
            rewritten: 1,
            changed: 2,
            files: [count(7, 2), second],
        };
        assert!(ledger(count(5, 0)).checked().is_ok());
        assert!(ledger(count(6, 0)).checked().is_err());
        assert!(ledger(count(4, 0)).checked().is_err());
    }
}
