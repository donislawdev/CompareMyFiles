//! What came out of comparing: the state of every row, and the causes behind all of them.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::allowed::Distance;
use crate::likeness::ColumnWays;
use crate::reason::{Reason, Reasons};
use crate::{ColumnPair, Side};

/// What the compared values of a pair of rows say. The strongest of them counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowState {
    Same,
    /// Every value is the same, and at least one is written in another way.
    Rewritten,
    Changed,
}

/// All values of one column that differ for the same reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cause {
    pub pair: ColumnPair,
    pub reasons: Reasons,
    /// What it makes of a row, unless another column says something stronger.
    pub state: RowState,
    pub rows: u64,
    /// The first such row, in the first file.
    pub example: u32,
    pub detail: Detail,
}

/// What a person needs to know about a cause besides its reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    None,
    /// The value that made its column a text: the file it is in, and its row there.
    Odd(Side, u32),
    /// With this distance allowed, these numbers would be the same.
    Distance(Distance),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Differences {
    pub(crate) rows: Vec<RowState>,
    /// How each compared column was read, where that had to be known.
    pub(crate) ways: ColumnWays,
    /// Those that change a value first, and then those with the most rows.
    pub causes: Vec<Cause>,
}

impl Differences {
    /// What came out of comparing this row of the first file with its partner.
    #[must_use]
    pub fn of(&self, first: usize) -> RowState {
        self.rows[first]
    }
}

/// In fewer rows a rounded number or a text cut off at the length of the longest one can be a
/// chance.
const ENOUGH: u64 = 2;

/// Reasons that were checked, and what they make of the row.
pub type Found = (Reasons, RowState);

/// Collects the causes, column after column.
#[derive(Default)]
pub struct Causes {
    column: BTreeMap<Found, (u64, u32)>,
    done: Vec<Cause>,
}

impl Causes {
    pub fn add(&mut self, found: Found, row: u32) {
        let (rows, example) = self.column.entry(found).or_insert((0, row));
        *rows += 1;
        *example = row.min(*example);
    }

    pub fn end_column(&mut self, pair: ColumnPair, detail: impl Fn(Reasons) -> Detail) {
        let is_chance = |found: &Found, rows: u64| {
            let is_weak = found.0.has(Reason::Rounded) || found.0.has(Reason::CutOff);
            is_weak && rows < ENOUGH
        };
        let all = core::mem::take(&mut self.column).into_iter();
        let (weak, column): (Vec<_>, Vec<_>) =
            all.partition(|(found, (rows, _))| is_chance(found, *rows));
        let mut column = BTreeMap::from_iter(column);
        for ((_, state), (rows, example)) in weak {
            let other = (Reasons::in_both(Reason::Other), state);
            let known = column.entry(other).or_insert((0, example));
            *known = (known.0 + rows, known.1.min(example));
        }
        let causes = column.into_iter().map(|(found, (rows, example))| Cause {
            pair,
            reasons: found.0,
            state: found.1,
            rows,
            example,
            detail: detail(found.0),
        });
        self.done.extend(causes);
    }

    pub fn finish(mut self) -> Vec<Cause> {
        // Sorting keeps the order of the columns where nothing else decides.
        self.done
            .sort_by_key(|cause| Reverse((cause.state, cause.rows)));
        self.done
    }
}
