//! Which rows belong together when no column says it: the rows are matched in the order in which
//! they stand, and a row that only one of the files has does not move the others.
//!
//! Rows that are the same and stand once in both files come first. They hold the files together,
//! so every other row is matched only with the rows between the same two of them.

mod alike;
mod band;
mod fill;
mod gap;
mod learn;
mod moved;
mod pairs;
mod signs;
mod unique;

use alloc::vec::Vec;
use core::mem;
use core::ops::Range;

use crate::key::counts_anew;
use crate::sample::thinned;
use crate::{ColumnPair, Matches, Side, Sides, Step};
use fill::Fill;
use gap::Gap;
use learn::{Learned, learn};
use moved::Moved;
use pairs::Pairs;
use signs::{Look, Signs};
use unique::UniqueRows;

/// A gap with not more pairs of rows than this is matched at once.
const SMALL: usize = 1_000;
/// Files with not more pairs of rows than this are one such gap. Every way to match them is
/// tried in a few milliseconds, and where all rows repeat, runs of them that look the same can
/// stand in two places by chance.
const SMALL_FILES: usize = 250_000;
/// A gap split this many times is not split again, so that the time does not grow with the square
/// of the rows.
const DEEPEST: u32 = 16;
/// Columns in which rows are compared to see how much they have in common.
const COMPARED_COLUMNS: usize = 32;
/// Cells that are compared in all gaps together, about a second of work.
const WORK: usize = 400_000_000;
/// Rows at the start of a gap from which is learned what agrees, and how many cells of them are
/// compared for it.
const LEARNED_ROWS: usize = 1_000;
const LEARNING: usize = 40_000_000;

pub struct OrderMatcher {
    /// Columns that say something about a row, so not a number that only counts the rows. After
    /// one row that is new it is another one in all rows below.
    columns: Vec<ColumnPair>,
    /// Not more than a few of them, for comparing one row with many.
    some_columns: Vec<ColumnPair>,
    signs: Signs,
    pairs: Pairs,
    /// Gaps that were not looked at yet, and those in which no row is the same.
    waiting: Vec<Gap>,
    left: Vec<Gap>,
    /// A gap with more pairs of rows than this is split.
    small: usize,
    /// The large gaps were split a second time.
    is_split_twice: bool,
    stage: Stage,
}

enum Stage {
    Reading(Vec<(Side, Range<usize>)>),
    Splitting(Option<UniqueRows>),
    /// Matching the start of a large gap, to see which columns agree.
    Learning(Fill),
    /// How many cells may still be compared, and in how many rows.
    Filling([usize; 2], Option<Fill>),
    Checking,
    Moving(Matches, Moved),
    Done(Matches),
}

impl OrderMatcher {
    #[must_use]
    pub fn new(sides: Sides) -> Self {
        let tables = [sides.first, sides.second];
        let compared = &sides.plan.compared;
        let telling = compared.iter().filter(|pair| !counts_anew(tables, **pair));
        let mut columns: Vec<ColumnPair> = telling.copied().collect();
        if columns.is_empty() {
            columns.clone_from(compared);
        }
        let rows = tables.map(crate::Table::rows);
        let all = Gap {
            rows: rows.map(|rows| 0..rows),
            depth: 0,
        };
        Self {
            some_columns: thinned(&columns, COMPARED_COLUMNS),
            signs: Signs::new(rows, by(&columns, Look::Texts)),
            pairs: Pairs::new(rows[0]),
            stage: Stage::Reading(all.parts().collect()),
            small: if all.pairs() > SMALL_FILES {
                SMALL
            } else {
                SMALL_FILES
            },
            waiting: Vec::from([all]),
            left: Vec::new(),
            is_split_twice: false,
            columns,
        }
    }

    /// Looks at about this many cells.
    pub fn step(&mut self, sides: Sides, cells: usize) -> Step {
        let rows = (cells / self.columns.len().max(1)).max(1);
        self.stage = match mem::replace(&mut self.stage, Stage::Checking) {
            Stage::Reading(mut unread) => match unread.pop() {
                Some((side, part)) => {
                    let until = part.end.min(part.start + rows);
                    self.signs.read(sides, side, part.start..until);
                    unread.extend((until < part.end).then_some((side, until..part.end)));
                    Stage::Reading(unread)
                }
                None => Stage::Splitting(None),
            },
            Stage::Splitting(Some(mut unique)) => {
                if unique.step(&self.signs, rows) == Step::More {
                    Stage::Splitting(Some(unique))
                } else {
                    self.split(unique);
                    Stage::Splitting(None)
                }
            }
            Stage::Splitting(None) => match self.next_unique() {
                Some(unique) => Stage::Splitting(Some(unique)),
                None => self.look_closer(sides),
            },
            Stage::Learning(mut fill) => {
                if fill.step(sides, &self.some_columns, cells) == Step::More {
                    Stage::Learning(fill)
                } else {
                    self.split_again(sides, &fill.finish().found.pairs)
                }
            }
            Stage::Filling([work, rows], Some(mut fill)) => {
                if fill.step(sides, &self.some_columns, cells) == Step::More {
                    Stage::Filling([work, rows], Some(fill))
                } else {
                    let filled = fill.finish();
                    let work = work + filled.work;
                    self.pairs.take(filled);
                    Stage::Filling([work, rows], None)
                }
            }
            Stage::Filling(work, None) => self.next_fill(sides, work),
            Stage::Checking => {
                if self.pairs.check(sides, &self.columns, rows) == Step::More {
                    Stage::Checking
                } else {
                    let partner = mem::take(&mut self.pairs.partner);
                    let matches = Matches::new(partner, sides.second.rows());
                    let moved = Moved::new(&matches);
                    Stage::Moving(matches, moved)
                }
            }
            Stage::Moving(mut matches, mut moved) => {
                if moved.step(sides, &self.columns, &matches, rows) == Step::More {
                    Stage::Moving(matches, moved)
                } else {
                    self.pairs.found.moved = moved.found;
                    matches.in_order = Some(self.pairs.found);
                    Stage::Done(matches)
                }
            }
            Stage::Done(matches) => {
                self.stage = Stage::Done(matches);
                return Step::Done;
            }
        };
        Step::More
    }

    /// The pairs. A row that stands lower in one file never belongs to one that stands higher in
    /// the other.
    #[must_use]
    pub fn finish(self) -> Matches {
        match self.stage {
            Stage::Done(matches) => matches,
            _ => Matches::new(self.pairs.partner, self.signs.rows(Side::Second)),
        }
    }

    /// The next gap that is worth splitting.
    fn next_unique(&mut self) -> Option<UniqueRows> {
        while let Some(mut gap) = self.waiting.pop() {
            gap.trim(&self.signs, &mut self.pairs.partner);
            if gap.is_one_sided() {
                continue;
            }
            if gap.pairs() > self.small && gap.depth < DEEPEST {
                return Some(UniqueRows::new(gap));
            }
            if gap.pairs() == 1 {
                // The most common gap: one row that changed.
                self.pairs.match_by_place(&gap);
            } else {
                self.left.push(gap);
            }
        }
        None
    }

    fn split(&mut self, unique: UniqueRows) {
        let (gap, same) = unique.finish();
        if same.is_empty() {
            self.left.push(gap);
        } else {
            self.waiting.extend(gap.split(&same));
        }
    }

    /// When large gaps are left, no row in them is the same, but in many of their columns the
    /// values can be.
    fn look_closer(&mut self, sides: Sides) -> Stage {
        let large = self.left.iter().filter(|gap| gap.pairs() > self.small);
        let largest = large.max_by_key(|gap| gap.pairs());
        if let Some(gap) = largest.filter(|_| !self.is_split_twice) {
            let start = Gap {
                rows: gap.rows.clone().map(|rows| {
                    let until = rows.end.min(rows.start + LEARNED_ROWS);
                    rows.start..until
                }),
                depth: 0,
            };
            return Stage::Learning(Fill::new(sides, &self.some_columns, start, LEARNING));
        }
        let rows = self.left.iter().flat_map(Gap::lengths).sum();
        Stage::Filling([WORK, rows], None)
    }

    /// Looks for the same rows in large gaps once more, by what these pairs say about the columns.
    fn split_again(&mut self, sides: Sides, pairs: &[[u32; 2]]) -> Stage {
        self.is_split_twice = true;
        self.signs.by = match learn(sides, &self.columns, pairs) {
            Learned::Columns(columns) => columns,
            Learned::Nothing => by(&self.columns, Look::Values),
            Learned::TooFew => return Stage::Splitting(None),
        };
        let all = mem::take(&mut self.left).into_iter();
        (self.waiting, self.left) = all.partition(|gap| gap.pairs() > self.small);
        for gap in &mut self.waiting {
            gap.depth = 0;
        }
        Stage::Reading(self.waiting.iter().flat_map(Gap::parts).collect())
    }

    /// Every gap gets its share of the work, by the number of its rows.
    fn next_fill(&mut self, sides: Sides, [work, rows]: [usize; 2]) -> Stage {
        let Some(gap) = self.left.pop() else {
            return Stage::Checking;
        };
        let of_gap: usize = gap.lengths().into_iter().sum();
        let share = work / rows.div_ceil(of_gap).max(1);
        let fill = Fill::new(sides, &self.some_columns, gap, share);
        Stage::Filling([work - share, rows - of_gap], Some(fill))
    }
}

/// All these columns, looked at the same way.
fn by(columns: &[ColumnPair], look: Look) -> Vec<(ColumnPair, Look)> {
    columns.iter().map(|pair| (*pair, look)).collect()
}

#[cfg(test)]
mod tests;
