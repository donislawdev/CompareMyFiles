//! Which row of the first file belongs to which row of the second one.
//!
//! Rows with the same key form a group. The time grows with the number of rows and not with
//! its square, also when one key repeats a hundred thousand times.

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::hash::{BuildHasher, Hash, Hasher};

use foldhash::fast::FixedState;
use hashbrown::HashTable;

use crate::matches::{NONE, number};
use crate::value::{Exact, Value};
use crate::{ColumnPair, Matches, Side, Sides, Step};

/// How each column of the key is read in the two files, or nothing for one compared as text.
pub type KeyWays = Vec<Option<[usize; 2]>>;

pub struct Matcher {
    /// Empty when the whole key is compared as text, which is what almost always happens.
    ways: KeyWays,
    /// Numbers of groups, found by the hash of their key.
    index: HashTable<u32>,
    /// The first row of each group in each file.
    heads: Vec<[u32; 2]>,
    /// The next row with the same key, for each row of each file.
    next: [Vec<u32>; 2],
    /// Rows not put into a group yet.
    left: [usize; 2],
    /// Groups whose rows are already paired.
    settled: usize,
    partner: Vec<u32>,
    without_key: [usize; 2],
    repeated_keys: [usize; 2],
}

impl Matcher {
    #[must_use]
    pub fn new(sides: Sides) -> Self {
        Self::by_value(sides, Vec::new())
    }

    /// Matches keys that are the same number or date, also when their texts differ.
    #[must_use]
    pub fn by_value(sides: Sides, ways: KeyWays) -> Self {
        let rows = Side::BOTH.map(|side| sides.table(side).rows());
        Self {
            ways,
            index: HashTable::with_capacity(rows[1]),
            heads: Vec::with_capacity(rows[1]),
            next: rows.map(|rows| vec![NONE; rows]),
            left: rows,
            settled: 0,
            partner: vec![NONE; rows[0]],
            without_key: [0; 2],
            repeated_keys: [0; 2],
        }
    }

    /// Handles about this many rows. A key that repeats more often is still one piece.
    pub fn step(&mut self, sides: Sides, rows: usize) -> Step {
        for side in [Side::Second, Side::First] {
            let left = self.left[side.index()];
            if left > 0 {
                let until = left.saturating_sub(rows);
                // From the last row up, so each group starts with its first row.
                for row in (until..left).rev() {
                    self.group(sides, side, row);
                }
                self.left[side.index()] = until;
                return Step::More;
            }
        }
        let until = self.heads.len().min(self.settled.saturating_add(rows));
        for group in self.settled..until {
            self.settle(sides, self.heads[group]);
        }
        self.settled = until;
        if until < self.heads.len() {
            Step::More
        } else {
            Step::Done
        }
    }

    #[must_use]
    pub fn finish(self) -> Matches {
        let second_rows = self.next[1].len();
        Matches::new(
            self.partner,
            second_rows,
            self.without_key,
            self.repeated_keys,
        )
    }

    /// The same, unless the rows were better matched by the texts of their keys. When as many
    /// keys of one file become one as rows find a partner, they are codes and not numbers, like
    /// the sections 1.1 and 1.10.
    #[must_use]
    pub fn finish_or(self, by_text: Matches) -> Matches {
        // With different notations one text has two values, so the texts cannot decide.
        let is_alike = self.ways.iter().flatten().all(|[a, b]| a == b);
        let by_value = self.finish();
        let gained = by_value.pairs().saturating_sub(by_text.pairs());
        let repeated = |matches: &Matches| matches.repeated_keys.iter().sum::<usize>();
        let merged = repeated(&by_value).saturating_sub(repeated(&by_text));
        if is_alike && merged >= gained {
            by_text
        } else {
            by_value
        }
    }

    fn group(&mut self, sides: Sides, side: Side, row: usize) {
        let key = &sides.plan.key;
        if sides
            .cells(key, side, row)
            .all(|cell| cell.trim().is_empty())
        {
            self.without_key[side.index()] += 1;
            return;
        }
        let ways = &self.ways;
        let hash = hash_key(ways, sides, side, row);
        let of_group = |heads: [u32; 2]| match heads {
            [first, NONE] => (Side::First, first as usize),
            [_, second] => (Side::Second, second as usize),
        };
        let found = self.index.find(hash, |&group| {
            let (other, head) = of_group(self.heads[group as usize]);
            if ways.is_empty() {
                let cells = sides.cells(key, side, row);
                return sides.cells(key, other, head).eq(cells);
            }
            key_cells(ways, sides, other, head).eq(key_cells(ways, sides, side, row))
        });
        if let Some(&group) = found {
            let head = &mut self.heads[group as usize][side.index()];
            self.next[side.index()][row] = *head;
            *head = number(row);
            return;
        }
        let group = number(self.heads.len());
        let mut heads = [NONE; 2];
        heads[side.index()] = number(row);
        self.heads.push(heads);
        self.index.insert_unique(hash, group, |&group| {
            let (other, head) = of_group(self.heads[group as usize]);
            hash_key(ways, sides, other, head)
        });
    }

    fn settle(&mut self, sides: Sides, heads: [u32; 2]) {
        let mut repeats = false;
        for (side, head) in heads.into_iter().enumerate() {
            if head != NONE && self.next[side][head as usize] != NONE {
                self.repeated_keys[side] += 1;
                repeats = true;
            }
        }
        let [first, second] = heads;
        if first == NONE || second == NONE {
            return;
        }
        if repeats {
            self.settle_repeated(sides, heads);
        } else {
            self.partner[first as usize] = second;
        }
    }

    /// Rows that are the same in every compared column go together first, and the rest goes
    /// in the order of the files.
    fn settle_repeated(&mut self, sides: Sides, heads: [u32; 2]) {
        let compared = &sides.plan.compared;
        let [first, second] = Side::BOTH.map(|side| {
            let next = &self.next[side.index()];
            let step = |row: &u32| Some(next[*row as usize]).filter(|&next| next != NONE);
            let mut rows: Vec<(u64, u32)> = core::iter::successors(Some(heads[side.index()]), step)
                .map(|row| (hash_row(sides, compared, side, row as usize), row))
                .collect();
            rows.sort_unstable();
            rows
        });
        let mut rest = [Vec::new(), Vec::new()];
        let (mut a, mut b) = (0, 0);
        while let (Some(&(hash, row)), Some(&(other_hash, other))) = (first.get(a), second.get(b)) {
            let order = hash.cmp(&other_hash);
            if order == Ordering::Equal && same_row(sides, compared, row, other) {
                self.partner[row as usize] = other;
            } else {
                rest[0].extend(order.is_le().then_some(row));
                rest[1].extend(order.is_ge().then_some(other));
            }
            a += usize::from(order.is_le());
            b += usize::from(order.is_ge());
        }
        rest[0].extend(first[a..].iter().map(|(_, row)| *row));
        rest[1].extend(second[b..].iter().map(|(_, row)| *row));
        rest.iter_mut().for_each(|rows| rows.sort_unstable());
        for (&row, &other) in rest[0].iter().zip(&rest[1]) {
            self.partner[row as usize] = other;
        }
    }
}

/// The hash only points at a candidate. The cells are always compared as well. Its seed is
/// fixed, so the work is the same every time.
fn hash_row(sides: Sides, columns: &[ColumnPair], side: Side, row: usize) -> u64 {
    let mut hasher = FixedState::default().build_hasher();
    // A text ends with a mark of its own here, so "a" and "bc" are not "ab" and "c".
    sides
        .cells(columns, side, row)
        .for_each(|cell| cell.hash(&mut hasher));
    hasher.finish()
}

/// A part of a key that is compared by its value or by its text.
#[derive(PartialEq, Eq, Hash)]
enum KeyCell<'a> {
    Value(Exact),
    Text(&'a str),
}

fn key_cells<'a>(
    ways: &'a KeyWays,
    sides: Sides<'a>,
    side: Side,
    row: usize,
) -> impl Iterator<Item = KeyCell<'a>> {
    let cells = sides.cells(&sides.plan.key, side, row).zip(ways);
    cells.map(move |(cell, way)| {
        let value = way.and_then(|way| Value::read(cell)?.exact(way[side.index()]));
        value.map_or(KeyCell::Text(cell), KeyCell::Value)
    })
}

fn hash_key(ways: &KeyWays, sides: Sides, side: Side, row: usize) -> u64 {
    if ways.is_empty() {
        return hash_row(sides, &sides.plan.key, side, row);
    }
    let mut hasher = FixedState::default().build_hasher();
    key_cells(ways, sides, side, row).for_each(|cell| cell.hash(&mut hasher));
    hasher.finish()
}

fn same_row(sides: Sides, columns: &[ColumnPair], first: u32, second: u32) -> bool {
    let second = sides.cells(columns, Side::Second, second as usize);
    sides.cells(columns, Side::First, first as usize).eq(second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Plan;
    use crate::table::tests::table;
    use alloc::string::{String, ToString};
    use core::ops::Range;

    /// A plan for two tables with the same columns.
    fn by_columns(key: Range<usize>, compared: Range<usize>) -> Plan {
        let pairs = |columns: Range<usize>| {
            let pair = |column| ColumnPair {
                first: column,
                second: column,
            };
            columns.map(pair).collect()
        };
        Plan {
            key: pairs(key),
            key_is_chosen: false,
            compared: pairs(compared),
            alone: [Vec::new(), Vec::new()],
            notation: crate::Notation::default(),
            allowed: crate::Allowed::default(),
        }
    }

    /// Partners by row, for tables with the columns `k` and `v`.
    fn matches(first: &str, second: &str, step: usize) -> Matches {
        let (first, second) = (table(first), table(second));
        // The key is the first column, and every other one is compared.
        let plan = by_columns(0..1, 1..2);
        let sides = Sides {
            first: &first,
            second: &second,
            plan: &plan,
        };
        let mut matcher = Matcher::new(sides);
        while matcher.step(sides, step) == Step::More {}
        matcher.finish()
    }

    fn partners(found: &Matches) -> Vec<Option<usize>> {
        let rows = found.pairs() + found.alone(Side::First).len();
        (0..rows).map(|row| found.partner(row)).collect()
    }

    #[test]
    fn rows_meet_by_key_in_any_order() {
        let found = matches("k|v\na|1\nb|2\nc|3", "k|v\nc|9\nx|1\na|1", 1);
        assert_eq!(partners(&found), [Some(2), None, Some(0)]);
        assert_eq!(found.alone(Side::First), [1]);
        assert_eq!(found.alone(Side::Second), [1]);
        assert_eq!((found.without_key, found.repeated_keys), ([0; 2], [0; 2]));
    }

    #[test]
    fn a_repeated_key_pairs_identical_rows_first_and_the_rest_in_order() {
        let first = "k|v\na|1\na|2\na|3\na|4\nb|1\nb|2";
        let second = "k|v\na|3\na|8\na|1\na|9\na|7";
        let found = matches(first, second, 2);
        assert_eq!(
            partners(&found),
            [Some(2), Some(1), Some(0), Some(3), None, None]
        );
        assert_eq!(found.alone(Side::Second), [4]);
        // `b` repeats too, although the second file does not have it at all.
        assert_eq!(found.repeated_keys, [2, 1]);
    }

    #[test]
    fn rows_without_a_key_never_meet() {
        let found = matches("k|v\n|1\n |1\na|1", "k|v\n|1\na|1", 9);
        assert_eq!(partners(&found), [None, None, Some(1)]);
        assert_eq!(found.without_key, [2, 1]);
    }

    #[test]
    fn leading_zeros_and_letter_case_make_another_key() {
        let found = matches("k|v\n007|1\nA|1", "k|v\n7|1\na|1", 9);
        assert_eq!(partners(&found), [None, None]);
    }

    #[test]
    fn a_key_of_two_columns_is_not_one_glued_text() {
        let (first, second) = (table("k|l\nA|BC"), table("k|l\nAB|C"));
        let plan = by_columns(0..2, 0..0);
        let sides = Sides {
            first: &first,
            second: &second,
            plan: &plan,
        };
        assert_ne!(
            hash_row(sides, &plan.key, Side::First, 0),
            hash_row(sides, &plan.key, Side::Second, 0)
        );
    }

    #[test]
    fn one_key_in_every_row_does_not_take_the_square_of_the_rows() {
        const ROWS: usize = 100_000;
        let text = |start: usize| {
            (start..start + ROWS).fold(String::from("k|v"), |text, v| {
                text + "\nsame|" + &v.to_string()
            })
        };
        // Half of the rows are identical. Every pair of rows would be ten billion tries.
        let found = matches(&text(0), &text(ROWS / 2), ROWS);
        assert_eq!(found.partner(ROWS / 2), Some(0));
        assert_eq!(found.partner(0), Some(ROWS / 2));
        assert!(Side::BOTH.iter().all(|&side| found.alone(side).is_empty()));
    }
}
