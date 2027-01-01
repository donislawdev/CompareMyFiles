//! Which column says which rows belong together, when nobody said it.
//!
//! The best key is the one by which the most values of the two files agree. Being unique is not
//! enough: a column with the number of the row is unique too, but after one inserted row it
//! puts every later row together with its neighbour. Such a number agrees whatever rows are put
//! together, so it is never counted as a sign that they belong together.

mod counter;
mod scan;

use alloc::vec;
use alloc::vec::Vec;

use crate::groups::{NONE, number};
use crate::sample::{spread, thinned};
use crate::value::ways;
use crate::{ColumnPair, KeyGuess, Matcher, Plan, Side, Sides, Step, Table};
use counter::only_counts;
use scan::Scan;

pub use counter::counts_anew;

/// Up to this many rows the answer is exact. In a longer table so many stand for all of them.
const LOOKED_AT: usize = 10_000;
/// Rows and columns in which the other values are compared.
const COMPARED_ROWS: usize = 1_000;
const COMPARED_COLUMNS: usize = 32;
/// After this many good columns the search ends. A key stands among the first columns.
const ENOUGH: usize = 100;
/// Columns that look equally good are counted in the whole table, but not more than this many.
const COUNTED: usize = 4;

pub struct KeySearch {
    waiting: vec::IntoIter<ColumnPair>,
    /// Columns that show whether two rows really belong together.
    compared: Vec<ColumnPair>,
    asked: Side,
    rows: Vec<u32>,
    scan: Option<Scan>,
    good: usize,
    /// The columns with the best score so far, in the order of the file.
    best: Vec<KeyGuess>,
    score: (usize, usize),
    /// The best of those that lead too few rows to a partner.
    weak: Option<KeyGuess>,
    count: Option<Counting>,
}

/// The rows a column really pairs, in the whole table.
struct Counting {
    waiting: vec::IntoIter<KeyGuess>,
    current: Option<(KeyGuess, Plan, Matcher)>,
    best: Option<(usize, KeyGuess)>,
}

impl KeySearch {
    /// Looks for the key among `candidates`. `pairs` are all columns both files have.
    #[must_use]
    pub fn new(tables: [&Table; 2], candidates: Vec<ColumnPair>, pairs: &[ColumnPair]) -> Self {
        let [first, second] = tables.map(Table::rows);
        let asked = if second < first {
            Side::Second
        } else {
            Side::First
        };
        let telling = pairs.iter().filter(|pair| !only_counts(tables, **pair));
        let telling: Vec<ColumnPair> = telling.copied().collect();
        let rows = spread(first.min(second), LOOKED_AT).map(number);
        Self {
            waiting: candidates.into_iter(),
            compared: thinned(&telling, COMPARED_COLUMNS),
            asked,
            rows: rows.collect(),
            scan: None,
            good: 0,
            best: Vec::new(),
            score: (0, 0),
            weak: None,
            count: None,
        }
    }

    /// Handles about this many rows.
    pub fn step(&mut self, tables: [&Table; 2], rows: usize) -> Step {
        if let Some(count) = &mut self.count {
            return count.step(tables, rows);
        }
        if let Some(mut scan) = self.scan.take() {
            if scan.step(tables, rows) == Step::More {
                self.scan = Some(scan);
            } else {
                self.judge(tables, scan);
            }
            return Step::More;
        }
        let next = self.waiting.next().filter(|_| self.good < ENOUGH);
        if let Some(pair) = next {
            if self.rows.is_empty() {
                // Nothing to pair, so the first column is as good as any other.
                self.best.push(self.guess(pair, 0));
                return Step::Done;
            }
            self.scan = Some(Scan::new(tables, pair, self.asked, &self.rows));
            return Step::More;
        }
        let all = self.rows.len() == tables[self.asked.index()].rows();
        if all || self.best.len() < 2 {
            return Step::Done;
        }
        let tied: Vec<KeyGuess> = self.best.iter().take(COUNTED).copied().collect();
        self.count = Some(Counting {
            waiting: tied.into_iter(),
            current: None,
            best: None,
        });
        Step::More
    }

    /// # Errors
    /// When no column is a good key: the best of the others, if one leads to any row at all.
    pub fn finish(self) -> Result<KeyGuess, Option<KeyGuess>> {
        let counted = self.count.and_then(|count| count.best);
        counted
            .map(|(_, guess)| guess)
            .or_else(|| self.best.first().copied())
            .ok_or(self.weak)
    }

    const fn guess(&self, pair: ColumnPair, partnered: usize) -> KeyGuess {
        KeyGuess {
            pair,
            partnered,
            looked_at: self.rows.len(),
        }
    }

    fn judge(&mut self, tables: [&Table; 2], scan: Scan) {
        let pair = scan.pair;
        let Some(partners) = scan.finish() else {
            return;
        };
        let partnered = partners.iter().filter(|&&partner| partner != NONE).count();
        let guess = self.guess(pair, partnered);
        if partnered * 2 < self.rows.len() {
            if partnered > self.weak.map_or(0, |weak| weak.partnered) {
                self.weak = Some(guess);
            }
            return;
        }
        self.good += 1;
        let score = (self.agreeing(tables, pair, &partners), partnered);
        if score > self.score {
            self.best.clear();
            self.score = score;
        }
        if score == self.score {
            self.best.push(guess);
        }
    }

    /// Values that agree in the rows this key puts together, the key among them unless it only
    /// counts the rows.
    fn agreeing(&self, tables: [&Table; 2], key: ColumnPair, partners: &[u32]) -> usize {
        let own = usize::from(!only_counts(tables, key));
        let rows: Vec<(u32, u32)> = self
            .rows
            .iter()
            .copied()
            .zip(partners.iter().copied())
            .collect();
        let of = |side: Side, pair: &ColumnPair, row: u32| {
            tables[side.index()].cell(pair.of(side), row as usize)
        };
        let agree = |(row, partner): (u32, u32)| {
            let others = self.compared.iter().filter(|pair| **pair != key);
            let same = others.filter(|pair| {
                let one = of(self.asked, pair, row);
                let other = of(self.asked.other(), pair, partner);
                one.text == other.text || !ways(one, other).is_empty()
            });
            own + same.count()
        };
        thinned(&rows, COMPARED_ROWS)
            .into_iter()
            .filter(|(_, partner)| *partner != NONE)
            .map(agree)
            .sum()
    }
}

impl Counting {
    fn step(&mut self, tables: [&Table; 2], rows: usize) -> Step {
        let [first, second] = tables;
        let Some((guess, plan, mut matcher)) = self.current.take() else {
            let every_row = first.rows().min(second.rows());
            let is_perfect = self.best.is_some_and(|(paired, _)| paired == every_row);
            let Some(guess) = self.waiting.next().filter(|_| !is_perfect) else {
                return Step::Done;
            };
            let plan = Plan::by_key_alone(guess.pair);
            let matcher = Matcher::new(Sides {
                first,
                second,
                plan: &plan,
            });
            self.current = Some((guess, plan, matcher));
            return Step::More;
        };
        let sides = Sides {
            first,
            second,
            plan: &plan,
        };
        if matcher.step(sides, rows) == Step::More {
            self.current = Some((guess, plan, matcher));
            return Step::More;
        }
        let paired = first.rows() - matcher.finish().alone(Side::First).len();
        if self.best.is_none_or(|(most, _)| paired > most) {
            self.best = Some((paired, guess));
        }
        Step::More
    }
}

#[cfg(test)]
mod tests;
