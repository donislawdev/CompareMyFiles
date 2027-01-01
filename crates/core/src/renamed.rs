//! Columns that look like one column with two names, judged by their values.
//!
//! This is only a proposal. Whether two columns are the same thing is for a person to say.

use alloc::vec;
use alloc::vec::Vec;
use core::mem;
use core::ops::Range;

use crate::judge::{Judge, Judgement, hashes_of_values};
use crate::sample::{hash_or_zero, spread};
use crate::table::PairedColumn;
use crate::value::Ways;
use crate::{Cell, ColumnPair, Matches, Notation, Plan, Side, Step, Table};

/// Pairs of rows in which every column meets every other one.
const LOOKED_AT: usize = 200;
/// Columns of one file that take part. More than this many without a partner is not a table
/// with a few changed names.
const COLUMNS: usize = 500;

/// Two columns that hold mostly the same values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Renamed {
    pub pair: ColumnPair,
    /// Paired rows with the same value in both columns.
    pub same: u64,
    /// Paired rows with a value in at least one of them.
    pub rows: u64,
}

/// Counts the columns that a look at a few rows found alike.
pub struct RenamedSearch {
    waiting: vec::IntoIter<ColumnPair>,
    stage: Stage,
    notation: Notation,
    found: Vec<Renamed>,
}

enum Stage {
    Next,
    Judging(ColumnPair, Judge),
    Counting(Renamed, Option<Judgement>, usize),
}

/// Hashes of what one column has in the rows looked at. 0 is an empty value.
struct Seen {
    texts: Vec<u64>,
    /// The same number or date has the same hash here, however it is written.
    values: Option<Vec<u64>>,
}

impl RenamedSearch {
    #[must_use]
    pub fn new(tables: [&Table; 2], plan: &Plan, matches: &Matches) -> Self {
        let paired = tables[0].rows() - matches.alone(Side::First).len();
        let [first, second] = &plan.alone;
        let mut alike = Vec::new();
        // One row is not enough to tell anything.
        if paired > 1 && !first.is_empty() && !second.is_empty() {
            let rows = paired_rows(tables[0].rows(), paired, matches);
            let see = |columns: &[usize], side: Side| -> Vec<Seen> {
                let of = |&(first, second): &(usize, usize)| match side {
                    Side::First => first,
                    Side::Second => second,
                };
                let table = tables[side.index()];
                let seen = |&column: &usize| {
                    let cells = rows.iter().map(|row| table.cell(column, of(row)));
                    let cells: Vec<Cell> = cells.collect();
                    let is_exact = plan.notation.exact;
                    Seen {
                        values: (!is_exact).then(|| hashes_of_values(&cells)).flatten(),
                        texts: cells.iter().map(|cell| hash_or_zero(cell.text)).collect(),
                    }
                };
                columns.iter().take(COLUMNS).map(seen).collect()
            };
            let pairs = best_pairs(&see(first, Side::First), &see(second, Side::Second));
            alike = pairs
                .into_iter()
                .map(|(a, b)| ColumnPair {
                    first: first[a],
                    second: second[b],
                })
                .collect();
        }
        Self {
            waiting: alike.into_iter(),
            stage: Stage::Next,
            notation: plan.notation,
            found: Vec::new(),
        }
    }

    /// Compares at most this many cells.
    pub fn step(&mut self, tables: [&Table; 2], matches: &Matches, cells: usize) -> Step {
        self.stage = match mem::replace(&mut self.stage, Stage::Next) {
            Stage::Next => {
                let Some(pair) = self.waiting.next() else {
                    return Step::Done;
                };
                Stage::Judging(pair, Judge::new(Ways::ALL))
            }
            Stage::Judging(pair, mut judge) => {
                let column = PairedColumn { tables, pair };
                if self.notation.exact {
                    Stage::Counting(Renamed::new(pair), None, 0)
                } else if judge.step(column, matches, cells) == Step::More {
                    Stage::Judging(pair, judge)
                } else {
                    Stage::Counting(Renamed::new(pair), judge.finish(&self.notation), 0)
                }
            }
            Stage::Counting(mut renamed, judgement, from) => {
                let pair = renamed.pair;
                let column = PairedColumn { tables, pair };
                let rows = column.rows(Side::First);
                let until = rows.min(from.saturating_add(cells));
                renamed.count(column, matches, judgement.as_ref(), from..until);
                if until < rows {
                    Stage::Counting(renamed, judgement, until)
                } else {
                    let is_alike = renamed.same * 2 >= renamed.rows;
                    self.found.extend(is_alike.then_some(renamed));
                    Stage::Next
                }
            }
        };
        Step::More
    }

    #[must_use]
    pub fn finish(self) -> Vec<Renamed> {
        self.found
    }
}

impl Renamed {
    const fn new(pair: ColumnPair) -> Self {
        let (same, rows) = (0, 0);
        Self { pair, same, rows }
    }

    fn count(
        &mut self,
        column: PairedColumn,
        matches: &Matches,
        judgement: Option<&Judgement>,
        rows: Range<usize>,
    ) {
        for (row, partner) in rows.filter_map(|row| Some((row, matches.partner(row)?))) {
            let value = column.cell(Side::First, row);
            let other = column.cell(Side::Second, partner);
            let is_empty = value.text.trim().is_empty() && other.text.trim().is_empty();
            let is_same = || match judgement {
                Some(judgement) => judgement.is_same(value, other),
                None => value.text == other.text,
            };
            self.rows += u64::from(!is_empty);
            self.same += u64::from(!is_empty && is_same());
        }
    }
}

fn paired_rows(rows: usize, paired: usize, matches: &Matches) -> Vec<(usize, usize)> {
    let mut wanted = spread(paired, LOOKED_AT).peekable();
    let pairs = (0..rows).filter_map(|row| Some((row, matches.partner(row)?)));
    let taken = pairs
        .enumerate()
        .filter(|(number, _)| wanted.next_if_eq(number).is_some());
    taken.map(|(_, pair)| pair).collect()
}

/// Pairs in which each column is the best partner of the other one, and no third column is as
/// good. When two are equally good the values cannot tell which one it is.
fn best_pairs(first: &[Seen], second: &[Seen]) -> Vec<(usize, usize)> {
    let mut best_of_first = vec![Best::default(); first.len()];
    let mut best_of_second = vec![Best::default(); second.len()];
    for (a, one) in first.iter().enumerate() {
        for (b, other) in second.iter().enumerate() {
            let same = likeness_of(one, other);
            best_of_first[a].meet(b, same);
            best_of_second[b].meet(a, same);
        }
    }
    let partner = |(a, best): (usize, &Best)| {
        let b = best.only()?;
        (best_of_second[b].only() == Some(a)).then_some((a, b))
    };
    best_of_first
        .iter()
        .enumerate()
        .filter_map(partner)
        .collect()
}

#[derive(Clone, Default)]
struct Best {
    same: usize,
    partner: usize,
    shared: bool,
}

impl Best {
    const fn meet(&mut self, partner: usize, same: usize) {
        if same > self.same {
            *self = Self {
                same,
                partner,
                shared: false,
            };
        } else if same == self.same {
            self.shared = true;
        }
    }

    fn only(&self) -> Option<usize> {
        (self.same > 0 && !self.shared).then_some(self.partner)
    }
}

/// Columns written alike agree by their texts, and others by their values.
fn likeness_of(one: &Seen, other: &Seen) -> usize {
    let by_value = one.values.as_ref().zip(other.values.as_ref());
    let by_value = by_value.map_or(0, |(one, other)| likeness(one, other));
    likeness(&one.texts, &other.texts).max(by_value)
}

/// In how many rows both columns have the same value, or 0 when that says nothing. A column that
/// is almost always `0` is like every other such column, so what counts is how much more they
/// agree in their own rows than in rows put together at random.
fn likeness(one: &[u64], other: &[u64]) -> usize {
    let agree = |shift: usize| {
        let moved = other[shift..].iter().chain(&other[..shift]);
        one.iter()
            .zip(moved)
            .filter(|(a, b)| a == b && **a != 0)
            .count()
    };
    let rows = one
        .iter()
        .zip(other)
        .filter(|(a, b)| **a != 0 || **b != 0)
        .count();
    let same = agree(0);
    if same * 2 < rows {
        return 0;
    }
    let by_chance = agree(one.len() / 2);
    let is_more = same.saturating_sub(by_chance) * 2 >= rows.saturating_sub(by_chance);
    if is_more { same } else { 0 }
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::String;

    use super::*;
    use crate::table::tests::table;

    /// What is found in two tables whose rows are already in the same order. The columns have
    /// no names in common.
    fn found(
        rows: usize,
        first: impl Fn(usize) -> String,
        second: impl Fn(usize) -> String,
    ) -> Vec<Renamed> {
        let text = |line: &dyn Fn(usize) -> String| {
            let header = String::from("a|b|c");
            table(&(0..rows).fold(header, |text, row| text + "\n" + &line(row)))
        };
        let (first, second) = (text(&first), text(&second));
        let columns = |table: &Table| {
            (0..table.names().len())
                .filter(|&c| !table.is_blank(c))
                .collect()
        };
        let plan = Plan {
            key: Vec::new(),
            by: crate::MatchedBy::GivenKey,
            compared: Vec::new(),
            alone: [columns(&first), columns(&second)],
            ignored: [Vec::new(), Vec::new()],
            notation: Notation::default(),
            allowed: crate::Allowed::default(),
        };
        let (tables, matches) = ([&first, &second], Matches::identical(rows));
        let mut search = RenamedSearch::new(tables, &plan, &matches);
        while search.step(tables, &matches, 7) == Step::More {}
        search.finish()
    }

    fn renamed(first: usize, second: usize, same: u64, rows: u64) -> Renamed {
        let pair = ColumnPair { first, second };
        Renamed { pair, same, rows }
    }

    #[test]
    fn a_column_is_known_by_its_values() {
        let price = |row: usize| row * 37 % 101;
        let answer = found(
            90,
            |row| format!("{}|{}|x{row}", price(row), row % 4),
            |row| {
                format!(
                    "y{row}|{}|{}",
                    row % 4,
                    if row % 30 == 0 { 999 } else { price(row) }
                )
            },
        );
        assert_eq!(answer, [renamed(0, 2, 87, 90), renamed(1, 1, 90, 90)]);
    }

    #[test]
    fn a_column_is_known_by_its_values_however_they_are_written() {
        let price = |row: usize| format!("{},{}0", row * 37 % 101, row % 10);
        let cost = |row: usize| format!("{}.{}", row * 37 % 101, row % 10);
        let paid = |row: usize| format!("{:02}.04.2026", row % 28 + 1);
        let day = |row: usize| format!("2026-04-{:02}", (row + row / 60) % 28 + 1);
        let answer = found(
            90,
            |row| format!("{}|{}", price(row), paid(row)),
            |row| format!("{}|{}", day(row), cost(row)),
        );
        assert_eq!(answer, [renamed(0, 1, 90, 90), renamed(1, 0, 60, 90)]);
    }

    #[test]
    fn values_that_agree_by_chance_say_nothing() {
        // Mostly 0 in both, and never 1 in the same row.
        let rare = |row: usize, on: usize| usize::from(row % 20 == on);
        assert_eq!(
            found(
                90,
                |row| format!("{}", rare(row, 3)),
                |row| format!("{}", rare(row, 9))
            ),
            []
        );
        assert_eq!(
            found(90, |row| format!("{row}"), |row| format!("{}", row + 1)),
            []
        );
        // Empty in most rows, and different where there is a value.
        let filled = |row: usize, text: &str| {
            if row.is_multiple_of(9) {
                text.into()
            } else {
                String::new()
            }
        };
        assert_eq!(
            found(90, |row| filled(row, "p|r"), |row| filled(row, "q|s")),
            []
        );
    }

    #[test]
    fn two_equally_good_partners_are_no_answer() {
        assert_eq!(
            found(9, |row| format!("{row}"), |row| format!("{row}|{row}")),
            []
        );
        assert_eq!(found(9, |_| "0".into(), |_| "0|0".into()), []);
        // Only one column of zeros on each side is still an answer.
        assert_eq!(
            found(9, |_| "0".into(), |_| "0".into()),
            [renamed(0, 0, 9, 9)]
        );
    }

    #[test]
    fn one_row_is_not_enough() {
        assert_eq!(found(1, |_| "a".into(), |_| "a".into()), []);
        assert_eq!(
            found(2, |row| format!("a{row}"), |row| format!("a{row}")),
            [renamed(0, 0, 2, 2)]
        );
    }
}
