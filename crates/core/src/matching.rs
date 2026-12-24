//! Which row of the first file belongs to which row of the second one.
//!
//! Rows with the same key form a group. The time grows with the number of rows and not with
//! its square, also when one key repeats a hundred thousand times.

use hashbrown::HashTable;

use crate::groups::{Groups, NONE, number};
use crate::likeness::{ColumnWays, Likeness};
use crate::plan::Place;
use crate::settle::{Rules, Settler};
use crate::{Matches, Side, Sides, Step};

pub struct Matcher {
    /// What makes two keys the same. Almost always it is only the same text.
    key: Likeness,
    /// Numbers of groups, found by the hash of their key.
    index: HashTable<u32>,
    groups: Groups,
    keeps_groups: bool,
    /// Rows not put into a group yet.
    left: [usize; 2],
    without_key: [usize; 2],
    settler: Settler,
}

impl Matcher {
    /// Matches the rows of tables by the texts of their keys. Items of lists are the same also
    /// when they are only written in another way.
    #[must_use]
    pub fn new(sides: Sides) -> Self {
        Self::by_value(sides, ColumnWays::new())
    }

    /// Matches keys that are the same number or date, also when their texts differ.
    #[must_use]
    pub fn by_value(sides: Sides, ways: ColumnWays) -> Self {
        let mut key = Likeness {
            ways,
            ..Likeness::PLAIN
        };
        if sides.plan.is_list() {
            key.ignored = sides.plan.ignored();
        }
        Self::by(sides, key)
    }

    /// Matches the rows once more, and now keys that are only written in another way are the
    /// same.
    #[must_use]
    pub fn loosely(sides: Sides, matches: &Matches) -> Self {
        let key = Likeness {
            ways: matches.key.ways.clone(),
            ignored: sides.plan.ignored(),
        };
        Self::by(sides, key)
    }

    fn by(sides: Sides, key: Likeness) -> Self {
        let rows = Side::BOTH.map(|side| sides.table(side).rows());
        Self {
            key,
            index: HashTable::with_capacity(rows[1]),
            groups: Groups::new(rows),
            keeps_groups: sides.plan.is_list(),
            left: rows,
            without_key: [0; 2],
            settler: Settler::new(rows[0]),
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
        let rules = Rules {
            key: &self.key,
            values: None,
        };
        self.settler.step(sides, &self.groups, rules, rows)
    }

    #[must_use]
    pub fn finish(self) -> Matches {
        let mut matches = self.settler.finish(self.groups, self.keeps_groups);
        matches.key = self.key;
        matches.without_key = self.without_key;
        matches
    }

    /// The same, unless the rows were better matched by the texts of their keys. When as many
    /// keys of one file become one as rows find a partner, they are codes and not numbers, like
    /// the sections 1.1 and 1.10.
    #[must_use]
    pub fn finish_or(self, by_text: Matches) -> Matches {
        // With different notations one text has two values, so the texts cannot decide.
        let is_alike = self.key.ways.iter().flatten().all(|[a, b]| a == b);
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
        let columns = &sides.plan.key;
        if sides.has_no_key((side, row)) {
            self.without_key[side.index()] += 1;
            return;
        }
        let key = &self.key;
        let hash = key.hash(sides, columns, (side, row));
        let place_of = |heads: [u32; 2]| -> Place {
            match heads {
                [first, NONE] => (Side::First, first as usize),
                [_, second] => (Side::Second, second as usize),
            }
        };
        let heads = &mut self.groups.heads;
        let found = self.index.find(hash, |&group| {
            let head = place_of(heads[group as usize]);
            key.is_same(sides, columns, [head, (side, row)])
        });
        if let Some(&group) = found {
            let head = &mut heads[group as usize][side.index()];
            self.groups.next[side.index()][row] = *head;
            *head = number(row);
            return;
        }
        let group = number(heads.len());
        let mut head = [NONE; 2];
        head[side.index()] = number(row);
        heads.push(head);
        self.index.insert_unique(hash, group, |&group| {
            key.hash(sides, columns, place_of(heads[group as usize]))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::tests::table;
    use crate::{ColumnPair, Plan};
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;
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
            by: crate::MatchedBy::GivenKey,
            compared: pairs(compared),
            alone: [Vec::new(), Vec::new()],
            ignored: [Vec::new(), Vec::new()],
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
        let [one, other] = Side::BOTH.map(|side| (side, 0));
        let hash = |place| Likeness::PLAIN.hash(sides, &plan.key, place);
        assert_ne!(hash(one), hash(other));
        assert!(!Likeness::PLAIN.is_same(sides, &plan.key, [one, other]));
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
