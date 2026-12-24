//! Rows that stand once in a gap of both files. They cannot be taken for others, so everything
//! else is matched between them.

use alloc::vec;
use alloc::vec::Vec;

use hashbrown::HashTable;
use hashbrown::hash_table::Entry;

use super::gap::Gap;
use super::signs::Signs;
use crate::Step;
use crate::groups::{NONE, number};

/// Where rows repeat a lot, so many in a row still hardly ever do.
const RUN: usize = 8;
/// With fewer such rows than one in this many, runs of rows are tried too.
const FEW: usize = 32;
/// More than one row has this sign.
const MANY: u32 = NONE - 1;

pub struct UniqueRows {
    gap: Gap,
    /// How many rows in a row are looked at as one.
    run: usize,
    seen: HashTable<Seen>,
    /// Rows of each file that were looked at.
    done: [usize; 2],
    /// The best that was found with shorter runs.
    found: Vec<[u32; 2]>,
}

struct Seen {
    sign: u64,
    /// The only row that has it in each file, or `NONE` or `MANY`.
    rows: [u32; 2],
}

impl UniqueRows {
    pub fn new(gap: Gap) -> Self {
        Self {
            seen: HashTable::with_capacity(gap.rows[0].len()),
            gap,
            run: 1,
            done: [0; 2],
            found: Vec::new(),
        }
    }

    /// Looks at about this many rows.
    pub fn step(&mut self, signs: &Signs, rows: usize) -> Step {
        for file in [0, 1] {
            let all = (self.gap.rows[file].len() + 1).saturating_sub(self.run);
            let from = self.done[file];
            let until = all.min(from.saturating_add(rows));
            if from < until {
                (from..until).for_each(|row| self.look(signs, file, row));
                self.done[file] = until;
                return Step::More;
            }
        }
        let found = self.chain();
        if found.len() > self.found.len() {
            self.found = found;
        }
        let shorter = self.gap.rows[0].len().min(self.gap.rows[1].len());
        if self.run == 1 && self.found.len() < shorter / FEW {
            self.run = RUN;
            self.done = [0; 2];
            self.seen.clear();
            return Step::More;
        }
        Step::Done
    }

    fn look(&mut self, signs: &Signs, file: usize, row: usize) {
        let row = self.gap.rows[file].start + row;
        let sign = signs.of(file, row, self.run);
        let entry = self
            .seen
            .entry(sign, |seen| seen.sign == sign, |seen| seen.sign);
        match entry {
            Entry::Occupied(mut seen) => {
                let seen = &mut seen.get_mut().rows[file];
                *seen = if *seen == NONE { number(row) } else { MANY };
            }
            // A row that the first file does not have is no use.
            Entry::Vacant(place) if file == 0 => {
                let rows = [number(row), NONE];
                place.insert(Seen { sign, rows });
            }
            Entry::Vacant(_) => {}
        }
    }

    /// The most of these rows that stand in the same order in both files.
    fn chain(&self) -> Vec<[u32; 2]> {
        let is_once = |row: &u32| *row < MANY;
        let once = self.seen.iter().map(|seen| seen.rows);
        let mut once: Vec<[u32; 2]> = once.filter(|rows| rows.iter().all(is_once)).collect();
        once.sort_unstable();
        longest_rise(&once)
    }

    /// The gap and the rows found in it, from the first one down.
    pub fn finish(self) -> (Gap, Vec<[u32; 2]>) {
        (self.gap, self.found)
    }
}

/// The longest choice of these pairs in which the second number rises too. The first one rises
/// already.
fn longest_rise(pairs: &[[u32; 2]]) -> Vec<[u32; 2]> {
    // For each length the pair with the lowest end, and before each pair the one it follows.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![usize::MAX; pairs.len()];
    for (place, [_, second]) in pairs.iter().enumerate() {
        let length = ends.partition_point(|&end| pairs[end][1] < *second);
        if length > 0 {
            before[place] = ends[length - 1];
        }
        if length == ends.len() {
            ends.push(place);
        } else {
            ends[length] = place;
        }
    }
    let last = ends.last().copied();
    let mut chain: Vec<[u32; 2]> = core::iter::successors(last, |&place| {
        Some(before[place]).filter(|&b| b != usize::MAX)
    })
    .map(|place| pairs[place])
    .collect();
    chain.reverse();
    chain
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn the_longest_rise_is_as_long_as_any_other(mut seconds in proptest::collection::vec(0..9_u32, 0..9)) {
            seconds.dedup();
            let pairs: Vec<[u32; 2]> = (0..).zip(&seconds).map(|(first, second)| [first, *second]).collect();
            let rises = |chain: &[[u32; 2]]| chain.windows(2).all(|two| two[0][1] < two[1][1]);
            let choices = 0..1_u32 << pairs.len();
            let longest = choices.filter_map(|choice| {
                let chosen = pairs.iter().filter(|pair| choice >> pair[0] & 1 == 1);
                let chosen: Vec<[u32; 2]> = chosen.copied().collect();
                rises(&chosen).then_some(chosen.len())
            });
            let found = longest_rise(&pairs);
            prop_assert!(rises(&found) && found.iter().all(|pair| pairs.contains(pair)));
            prop_assert_eq!(Some(found.len()), longest.max());
        }
    }
}
