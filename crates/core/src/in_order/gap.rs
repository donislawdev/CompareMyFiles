//! Rows of both files between two places that are already matched.

use alloc::vec::Vec;
use core::ops::Range;

use super::signs::Signs;
use crate::Side;
use crate::groups::number;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// The rows of each file.
    pub rows: [Range<usize>; 2],
    /// How many times a gap was split to get this one.
    pub depth: u32,
}

impl Gap {
    pub fn lengths(&self) -> [usize; 2] {
        [self.rows[0].len(), self.rows[1].len()]
    }

    /// Whether only one of the files has rows here, so there is nothing to match.
    pub fn is_one_sided(&self) -> bool {
        self.lengths().contains(&0)
    }

    /// Its rows, file by file.
    pub fn parts(&self) -> impl Iterator<Item = (Side, Range<usize>)> + use<> {
        Side::BOTH.into_iter().zip(self.rows.clone())
    }

    /// The same with the file that has more rows here first.
    pub fn longer_first(&self) -> [(Side, Range<usize>); 2] {
        let [first, second] = self.rows.clone();
        let mut sides = [(Side::First, first), (Side::Second, second)];
        if sides[0].1.len() < sides[1].1.len() {
            sides.reverse();
        }
        sides
    }

    /// How many pairs its rows could make.
    pub fn pairs(&self) -> usize {
        let [first, second] = self.lengths();
        first.saturating_mul(second)
    }

    /// Matches the rows it begins and ends with as long as they are the same in both files, and
    /// leaves them out.
    pub fn trim(&mut self, signs: &Signs, partner: &mut [u32]) {
        while !self.is_one_sided() {
            let [first, second] = &mut self.rows;
            if signs.are_same(first.start, second.start) {
                partner[first.start] = number(second.start);
                first.start += 1;
                second.start += 1;
            } else if signs.are_same(first.end - 1, second.end - 1) {
                first.end -= 1;
                second.end -= 1;
                partner[first.end] = number(second.end);
            } else {
                return;
            }
        }
    }

    /// The gaps between these rows, which are the same in both files. Each of them is the first
    /// one of its gap.
    pub fn split(self, same: &[[u32; 2]]) -> impl Iterator<Item = Self> {
        let depth = self.depth + 1;
        let [first, second] = self.rows;
        let ends = same.iter().map(|rows| rows.map(|row| row as usize));
        let ends: Vec<[usize; 2]> = ends.chain([[first.end, second.end]]).collect();
        let mut start = [first.start, second.start];
        ends.into_iter().map(move |end| {
            let rows = [start[0]..end[0], start[1]..end[1]];
            start = end;
            Self { rows, depth }
        })
    }
}
