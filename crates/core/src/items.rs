//! Two lists as a person sees them: each item once, and how many times it stands on each list.

use alloc::vec::Vec;

use crate::{Matches, Side, Sides, Step};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Items {
    /// Items only this list has: the row where each stands first, in the order of the list.
    pub only: [Vec<u32>; 2],
    /// Items on both lists, in the order of the first one.
    pub both: Vec<[u32; 2]>,
    /// Items that stand more than once on a list. Each is in one of the groups above too.
    pub repeated: Vec<Repeated>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repeated {
    /// The row where it stands first on each list, if it is there.
    pub rows: [Option<u32>; 2],
    pub times: [u64; 2],
    /// It is written in more than one way.
    pub is_rewritten: bool,
}

impl Items {
    /// Whether an item is missing on one of the lists, or repeated there more or fewer times.
    #[must_use]
    pub fn differ(&self) -> bool {
        let is_uneven = |item: &Repeated| item.times[0] != item.times[1];
        self.only.iter().any(|only| !only.is_empty()) || self.repeated.iter().any(is_uneven)
    }

    fn sorted(mut self) -> Self {
        self.only.iter_mut().for_each(|only| only.sort_unstable());
        self.both.sort_unstable();
        let place = |item: &Repeated| (item.rows[0].is_none(), item.rows);
        self.repeated.sort_unstable_by_key(place);
        self
    }
}

/// Collects the items from the groups of rows that are the same.
pub struct ItemCount {
    items: Items,
    /// Groups not looked at yet.
    left: usize,
    rows: [u64; 2],
}

impl ItemCount {
    #[must_use]
    pub fn new(matches: &Matches) -> Self {
        Self {
            items: Items::default(),
            left: matches.groups.as_ref().map_or(0, |all| all.heads.len()),
            rows: [0; 2],
        }
    }

    /// Handles this many groups. An item that repeats very often is still one piece.
    pub fn step(&mut self, sides: Sides, matches: &Matches, number: usize) -> Step {
        let until = self.left.saturating_sub(number);
        // The groups were found from the end of the lists, so this is close to their order.
        for group in (until..self.left).rev() {
            self.add(sides, matches, group);
        }
        self.left = until;
        if until > 0 { Step::More } else { Step::Done }
    }

    /// The items, and the rows of each list that they stand in.
    #[must_use]
    pub fn finish(self) -> (Items, [u64; 2]) {
        (self.items.sorted(), self.rows)
    }

    fn add(&mut self, sides: Sides, matches: &Matches, group: usize) {
        let Some(groups) = &matches.groups else {
            return;
        };
        let rows = Side::BOTH.map(|side| groups.rows(group, side).next());
        let times = Side::BOTH.map(|side| groups.rows(group, side).count() as u64);
        self.rows = [self.rows[0] + times[0], self.rows[1] + times[1]];
        match rows {
            [Some(first), Some(second)] => self.items.both.push([first, second]),
            [first, second] => {
                self.items.only[0].extend(first);
                self.items.only[1].extend(second);
            }
        }
        if times.iter().all(|&times| times < 2) {
            return;
        }
        let mut texts = Side::BOTH.into_iter().flat_map(|side| {
            let rows = groups.rows(group, side);
            rows.flat_map(move |row| sides.texts(&sides.plan.key, side, row as usize))
        });
        let first = texts.next();
        self.items.repeated.push(Repeated {
            rows,
            times,
            is_rewritten: texts.any(|text| Some(text) != first),
        });
    }
}
