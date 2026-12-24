//! Putting rows with the same key together, one row of each file.
//!
//! Most keys stand in a row of their own. Where one repeats, the rows that agree the most go
//! first: those with the same texts, then those with the same values, and the rest in the order
//! of the files.

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::groups::{Groups, NONE};
use crate::likeness::Likeness;
use crate::{Differences, Matches, Side, Sides, Step};

/// How the rows of a group are compared.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    /// What made their keys the same.
    pub key: &'a Likeness,
    /// How the other columns are read, once this is known.
    pub values: Option<&'a Likeness>,
}

/// Rows go together when these parts of them are the same. Nothing stands for a part that does
/// not matter this time.
#[derive(Clone, Copy)]
struct Pass<'a> {
    key: Option<&'a Likeness>,
    compared: Option<&'a Likeness>,
}

pub struct Settler {
    /// Groups whose rows are already paired.
    done: usize,
    partner: Vec<u32>,
    repeated_keys: [usize; 2],
    /// Somewhere nothing but the order of the rows decided.
    by_order: bool,
}

impl Settler {
    pub fn new(first_rows: usize) -> Self {
        Self {
            done: 0,
            partner: vec![NONE; first_rows],
            repeated_keys: [0; 2],
            by_order: false,
        }
    }

    /// Handles this many groups. A key that repeats very often is still one piece.
    pub fn step(&mut self, sides: Sides, groups: &Groups, rules: Rules, number: usize) -> Step {
        let until = groups.heads.len().min(self.done.saturating_add(number));
        for group in self.done..until {
            self.settle(sides, groups, rules, group);
        }
        self.done = until;
        if until < groups.heads.len() {
            Step::More
        } else {
            Step::Done
        }
    }

    pub fn finish(self, groups: Groups, keeps_groups: bool) -> Matches {
        let mut matches = Matches::new(self.partner, groups.next[1].len());
        matches.repeated_keys = self.repeated_keys;
        matches.groups = (keeps_groups || self.by_order).then_some(groups);
        matches
    }

    fn settle(&mut self, sides: Sides, groups: &Groups, rules: Rules, group: usize) {
        let heads = groups.heads[group];
        let mut repeats = false;
        for (side, head) in heads.into_iter().enumerate() {
            if head != NONE && groups.next[side][head as usize] != NONE {
                self.repeated_keys[side] += 1;
                repeats = true;
            }
        }
        let [first, second] = heads;
        if first == NONE || second == NONE {
            return;
        }
        if repeats {
            let rows = Side::BOTH.map(|side| groups.rows(group, side).collect());
            self.settle_repeated(sides, rules, rows);
        } else {
            self.partner[first as usize] = second;
        }
    }

    fn settle_repeated(&mut self, sides: Sides, rules: Rules, mut rest: [Vec<u32>; 2]) {
        const TEXTS: Option<&Likeness> = Some(&Likeness::PLAIN);
        // Keys can be the same although their texts differ, and the same text goes first.
        let keys = [TEXTS, None].into_iter();
        for key in keys.skip(usize::from(rules.key.is_plain())) {
            let values = rules.values.map(Some);
            let compared = [Some(TEXTS), values, Some(None)];
            for compared in compared.into_iter().flatten() {
                if rest.iter().any(Vec::is_empty) {
                    return;
                }
                let is_choice = rest.iter().any(|rows| rows.len() > 1);
                self.by_order |= compared.is_none() && is_choice;
                rest = self.pair(sides, Pass { key, compared }, rest);
            }
        }
    }

    /// Puts rows together that are the same in this pass, and returns the others.
    fn pair(&mut self, sides: Sides, pass: Pass, rows: [Vec<u32>; 2]) -> [Vec<u32>; 2] {
        let [mut first, mut second] = rows.map(Vec::into_iter);
        let hashes = |side: Side, rows: &mut dyn Iterator<Item = u32>| {
            let mut hashes: Vec<(u64, u32)> =
                rows.map(|row| (pass.hash(sides, side, row), row)).collect();
            hashes.sort_unstable();
            hashes
        };
        let first = hashes(Side::First, &mut first);
        let second = hashes(Side::Second, &mut second);
        let mut rest = [Vec::new(), Vec::new()];
        let (mut a, mut b) = (0, 0);
        while let (Some(&(hash, row)), Some(&(other_hash, other))) = (first.get(a), second.get(b)) {
            let order = hash.cmp(&other_hash);
            if order == Ordering::Equal && pass.is_same(sides, [row, other]) {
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
        rest
    }
}

impl Pass<'_> {
    /// Without any part that matters every row has the same hash, so they go in their order.
    fn hash(self, sides: Sides, side: Side, row: u32) -> u64 {
        let place = (side, row as usize);
        let plan = sides.plan;
        let key = self.key.map_or(0, |key| key.hash(sides, &plan.key, place));
        let compared = self
            .compared
            .map_or(0, |compared| compared.hash(sides, &plan.compared, place));
        key.rotate_left(1) ^ compared
    }

    fn is_same(self, sides: Sides, [first, second]: [u32; 2]) -> bool {
        let places = [
            (Side::First, first as usize),
            (Side::Second, second as usize),
        ];
        let plan = sides.plan;
        let is_same = |likeness: Option<&Likeness>, columns| {
            likeness.is_none_or(|likeness| likeness.is_same(sides, columns, places))
        };
        is_same(self.key, &plan.key) && is_same(self.compared, &plan.compared)
    }
}

/// Puts rows with a repeated key together once more, when it is known how their values are read.
/// Until then `1.50` and `1.5` are two texts.
pub struct Resettler {
    matches: Matches,
    values: Likeness,
    /// Nothing when no pair could change.
    again: Option<(Groups, Settler)>,
}

impl Resettler {
    #[must_use]
    pub fn new(sides: Sides, mut matches: Matches, differences: &Differences) -> Self {
        let values = Likeness {
            ways: differences.ways.clone(),
            ignored: sides.plan.ignored(),
        };
        let is_useful = !differences.causes.is_empty() && !values.is_plain();
        let is_useful = is_useful && !sides.plan.compared.is_empty();
        let groups = matches.groups.take().filter(|_| is_useful);
        Self {
            again: groups.map(|groups| (groups, Settler::new(sides.first.rows()))),
            matches,
            values,
        }
    }

    /// Handles this many groups.
    pub fn step(&mut self, sides: Sides, number: usize) -> Step {
        let rules = Rules {
            key: &self.matches.key,
            values: Some(&self.values),
        };
        match &mut self.again {
            Some((groups, settler)) => settler.step(sides, groups, rules, number),
            None => Step::Done,
        }
    }

    /// The matches, and whether any of them is another one now.
    #[must_use]
    pub fn finish(self) -> (Matches, bool) {
        let Some((groups, settler)) = self.again else {
            return (self.matches, false);
        };
        let mut found = settler.finish(groups, false);
        found.groups = None;
        found.key = self.matches.key.clone();
        found.without_key = self.matches.without_key;
        let is_other = found != self.matches;
        (found, is_other)
    }
}
