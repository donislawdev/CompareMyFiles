//! Rows without a partner whose keys are almost the same: `ab-1` and `AB-1`, or `007` and `7`.
//!
//! Nobody said that they belong together, so the program only counts them and says why their keys
//! differ. Only rows left without a partner are looked at.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use hashbrown::HashTable;

use crate::fold;
use crate::likeness::Likeness;
use crate::reason::{ReasonSet, Reasons};
use crate::{Matches, Plan, Side, Sides, Step};

/// Rows whose keys differ for the same reasons from a key of the other file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearKey {
    pub reasons: Reasons,
    /// Rows of the second file.
    pub rows: u64,
    /// A row of each file that shows it.
    pub example: [u32; 2],
}

impl NearKey {
    /// Whether these keys are the same for the person who asked.
    #[must_use]
    pub fn is_allowed(&self, plan: &Plan) -> bool {
        self.reasons.is_only(plan.ignored())
    }
}

pub struct NearSearch {
    key: Likeness,
    /// Rows of the first file, one for each key.
    index: HashTable<u32>,
    /// Those of the first file are put into the index, and then those of the second looked for.
    side: Side,
    at: usize,
    found: BTreeMap<Reasons, (u64, [u32; 2])>,
}

impl NearSearch {
    /// Looks for keys that differ for any reason that shows in their texts.
    #[must_use]
    pub fn new(matches: &Matches) -> Self {
        Self::ignoring(matches, ReasonSet::ALL)
    }

    /// Looks only for keys that are the same for the person who asked. Nothing when the rows
    /// were already matched that way.
    #[must_use]
    pub fn allowed(sides: Sides, matches: &Matches) -> Option<Self> {
        let ignored = sides.plan.ignored();
        (matches.key.ignored != ignored).then(|| Self::ignoring(matches, ignored))
    }

    fn ignoring(matches: &Matches, ignored: ReasonSet) -> Self {
        let ways = matches.key.ways.clone();
        Self {
            key: Likeness { ways, ignored },
            index: HashTable::new(),
            side: Side::First,
            at: 0,
            found: BTreeMap::new(),
        }
    }

    /// Handles about this many rows.
    pub fn step(&mut self, sides: Sides, matches: &Matches, rows: usize) -> Step {
        let alone = matches.alone(self.side);
        let until = alone.len().min(self.at.saturating_add(rows));
        for &row in &alone[self.at..until] {
            if !sides.has_no_key((self.side, row as usize)) {
                match self.side {
                    Side::First => self.add(sides, row),
                    Side::Second => self.search(sides, row),
                }
            }
        }
        self.at = until;
        match self.side {
            _ if until < alone.len() => Step::More,
            Side::First => {
                (self.side, self.at) = (Side::Second, 0);
                Step::More
            }
            Side::Second => Step::Done,
        }
    }

    /// Those with the most rows first.
    #[must_use]
    pub fn finish(self) -> Vec<NearKey> {
        let found = self.found.into_iter();
        let mut found: Vec<NearKey> = found
            .map(|(reasons, (rows, example))| NearKey {
                reasons,
                rows,
                example,
            })
            .collect();
        found.sort_by_key(|near| core::cmp::Reverse(near.rows));
        found
    }

    fn add(&mut self, sides: Sides, row: u32) {
        let (key, columns) = (&self.key, &sides.plan.key);
        let place = |row: u32| (Side::First, row as usize);
        let hash = key.hash(sides, columns, place(row));
        let is_same = |other: &u32| key.is_same(sides, columns, [place(*other), place(row)]);
        let rehash = |other: &u32| key.hash(sides, columns, place(*other));
        self.index.entry(hash, is_same, rehash).or_insert(row);
    }

    fn search(&mut self, sides: Sides, row: u32) {
        let (key, columns) = (&self.key, &sides.plan.key);
        let place = (Side::Second, row as usize);
        let hash = key.hash(sides, columns, place);
        let found = self.index.find(hash, |&first| {
            key.is_same(sides, columns, [(Side::First, first as usize), place])
        });
        if let Some(&first) = found {
            let example = [first, row];
            let found = self.found.entry(reasons(sides, example));
            found.or_insert((0, example)).0 += 1;
        }
    }
}

/// Why the keys of these two rows differ, all columns of the key together.
fn reasons(sides: Sides, rows: [u32; 2]) -> Reasons {
    let [first, second] =
        Side::BOTH.map(|side| sides.texts(&sides.plan.key, side, rows[side.index()] as usize));
    first
        .zip(second)
        .filter(|(one, other)| one != other)
        .filter_map(|(one, other)| fold::explain(one, other, ReasonSet::ALL))
        .fold(Reasons::default(), Reasons::or)
}
