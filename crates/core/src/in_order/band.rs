//! The best way to match the rows of one gap: the one in which the most values agree.
//!
//! Every row of the file with more rows here is compared with a band of rows of the other one,
//! and the band follows the best way found so far. One that is as wide as the gap has every way
//! there is.

use alloc::vec;
use alloc::vec::Vec;
use core::mem;
use core::ops::Range;

use super::alike::Rows;
use super::gap::Gap;
use crate::groups::number;
use crate::{ColumnPair, Side, Sides, Step};

/// What the best way does at one place.
const SKIPS_LONG: u8 = 0;
const SKIPS_SHORT: u8 = 1;
const PAIRS: u8 = 2;
const NOWHERE: i64 = i64::MIN / 2;
/// One part in so many of the band lies behind the best way, and the rest before it. For a row
/// that only the longer side has the band waits, but rows that only the shorter one has must fit
/// into the part before it.
const BEHIND: usize = 4;

pub struct Band {
    /// The rows of the longer side of the gap and those of the shorter one.
    sides: [(Side, Range<usize>); 2],
    width: usize,
    row: Rows,
    /// The rows of the shorter side in the band, each in the place of one that has left it. The
    /// shorter one, so that a single row next to a million of them does not fill the memory.
    others: Rows,
    /// Rows of the shorter side that were read.
    read: usize,
    /// Where the band starts after each number of rows of the longer side. The start is a number
    /// of rows of the shorter one that are used by then.
    starts: Vec<usize>,
    /// The best score up to each place of the band, now and one row before.
    scores: Vec<i64>,
    before: Vec<i64>,
    /// What gave it, for every row.
    choices: Vec<u8>,
}

/// Rows of a gap that belong together, from the first one down.
#[derive(Debug, Default)]
pub struct Found {
    pub pairs: Vec<[u32; 2]>,
    pub score: i64,
}

impl Band {
    /// The width is at least 2, and not more than one place for each row of the shorter side and
    /// one before them.
    pub fn new(sides: Sides, columns: &[ColumnPair], gap: &Gap, width: usize) -> Self {
        let sides_of_gap = gap.longer_first();
        Self {
            row: Rows::new(sides, columns, 1),
            others: Rows::new(sides, columns, width),
            read: 0,
            starts: vec![0],
            scores: vec![0; width],
            before: vec![0; width],
            choices: Vec::with_capacity(sides_of_gap[0].1.len() * width),
            sides: sides_of_gap,
            width,
        }
    }

    /// Compares about this many cells.
    pub fn step(&mut self, sides: Sides, columns: &[ColumnPair], cells: usize) -> Step {
        let of_row = (self.width * columns.len()).max(1);
        let [(long, rows), (short, others)] = self.sides.clone();
        for _ in 0..(cells / of_row).max(1) {
            let row = self.starts.len() - 1;
            if row == rows.len() {
                return Step::Done;
            }
            self.row.read(0, sides, columns, (long, rows.start + row));
            let start = self.next_start();
            let below = start + self.width - 1;
            // Rows above the band are not needed any more.
            for other in self.read.max(start.saturating_sub(1))..below {
                let place = (short, others.start + other);
                self.others.read(other % self.width, sides, columns, place);
            }
            self.read = below;
            self.choose(start);
        }
        Step::More
    }

    fn next_start(&self) -> usize {
        let last = self.starts[self.starts.len() - 1];
        let best = self.scores[self.width - 1];
        // The scores never fall from one place to the next.
        let place = self.scores.partition_point(|score| *score < best);
        let follows = (last + place + 1).saturating_sub(self.width / BEHIND);
        let lowest = self.sides[1].1.len() + 1 - self.width;
        follows.clamp(last, lowest)
    }

    /// Finds the best way to each place of the band after one more row of the longer side.
    fn choose(&mut self, start: usize) {
        let moved = start - self.starts[self.starts.len() - 1];
        self.starts.push(start);
        mem::swap(&mut self.scores, &mut self.before);
        let before = |place: Option<usize>| {
            let score = place.and_then(|place| self.before.get(place));
            score.copied().unwrap_or(NOWHERE)
        };
        let mut last = NOWHERE;
        for place in 0..self.width {
            let mut best = (before(Some(place + moved)), SKIPS_LONG);
            if last > best.0 {
                best = (last, SKIPS_SHORT);
            }
            let pair = before((place + moved).checked_sub(1));
            if pair != NOWHERE {
                let other = (start + place - 1) % self.width;
                let score = self.row.score(0, &self.others, other);
                // Two rows that agree in half of their values are still better than none.
                let pair = pair + i64::from(2 * score + 1);
                if score >= 0 && pair >= best.0 {
                    best = (pair, PAIRS);
                }
            }
            last = best.0;
            self.scores[place] = best.0;
            self.choices.push(best.1);
        }
    }

    pub fn finish(self) -> Found {
        let [(long, of_long), (_, of_short)] = self.sides;
        let mut pairs = Vec::new();
        let mut rows = self.starts.len() - 1;
        let mut others = self.starts[rows] + self.width - 1;
        while rows > 0 {
            let place = others - self.starts[rows];
            match self.choices[(rows - 1) * self.width + place] {
                PAIRS => {
                    rows -= 1;
                    others -= 1;
                    let mut pair = [of_long.start + rows, of_short.start + others].map(number);
                    if long == Side::Second {
                        pair.reverse();
                    }
                    pairs.push(pair);
                }
                SKIPS_SHORT => others -= 1,
                _ => rows -= 1,
            }
        }
        pairs.reverse();
        Found {
            pairs,
            score: self.scores[self.width - 1],
        }
    }
}
