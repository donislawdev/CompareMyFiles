//! The rows that were matched so far, and those of them that are not sure.

use alloc::vec;
use alloc::vec::Vec;

use super::alike::are_alike;
use super::fill::Filled;
use super::gap::Gap;
use crate::groups::{NONE, number};
use crate::matches::InOrder;
use crate::{ColumnPair, Sides, Step};

pub struct Pairs {
    pub partner: Vec<u32>,
    pub found: InOrder,
    /// Rows from here on belong together, as many of them, because of nothing but their place.
    by_place: Vec<([usize; 2], usize)>,
}

impl Pairs {
    pub fn new(first_rows: usize) -> Self {
        Self {
            partner: vec![NONE; first_rows],
            found: InOrder::default(),
            by_place: Vec::new(),
        }
    }

    /// Takes the best way through a gap.
    pub fn take(&mut self, filled: Filled) {
        let Filled { gap, found, .. } = filled;
        if filled.is_cut_short {
            for (untried, rows) in self.found.untried.iter_mut().zip(gap.lengths()) {
                *untried += rows as u64;
            }
        }
        for [first, second] in &found.pairs {
            self.partner[*first as usize] = *second;
        }
        for (place, mut gap) in gap.split(&found.pairs).enumerate() {
            if place > 0 {
                // It begins with a pair.
                gap.rows.iter_mut().for_each(|rows| rows.start += 1);
            }
            let [first, second] = gap.lengths();
            if first == second {
                self.match_by_place(&gap);
            }
        }
    }

    /// As many rows of both files between the same two pairs, and nothing says more about them.
    pub fn match_by_place(&mut self, gap: &Gap) {
        let [first, second] = &gap.rows;
        for (row, other) in first.clone().zip(second.clone()) {
            self.partner[row] = number(other);
        }
        if !first.is_empty() {
            self.by_place
                .push(([first.start, second.start], first.len()));
        }
    }

    /// Counts the rows that have less than half of their values in common with their partner, in
    /// about this many rows.
    pub fn check(&mut self, sides: Sides, columns: &[ColumnPair], mut rows: usize) -> Step {
        while rows > 0 {
            let Some((starts, length)) = self.by_place.pop() else {
                return Step::Done;
            };
            let now = length.min(rows);
            let pairs = (0..now).map(|row| starts.map(|start| start + row));
            let different = pairs.filter(|pair| !are_alike(sides, columns, *pair));
            self.found.by_place += different.count() as u64;
            if now < length {
                let starts = starts.map(|start| start + now);
                self.by_place.push((starts, length - now));
            }
            rows -= now;
        }
        Step::More
    }
}
