//! Rows without a partner that the other file has too, only in another place.

use hashbrown::HashTable;

use crate::likeness::Likeness;
use crate::{ColumnPair, Matches, Side, Sides, Step};

pub struct Moved {
    /// Rows of the first file without a partner, each with how many like it are left.
    left: HashTable<(u32, u32)>,
    /// Rows without a partner that were looked at in each file.
    done: [usize; 2],
    pub found: u64,
}

impl Moved {
    pub fn new(matches: &Matches) -> Self {
        Self {
            left: HashTable::with_capacity(matches.alone(Side::First).len()),
            done: [0; 2],
            found: 0,
        }
    }

    /// Looks at about this many rows.
    pub fn step(
        &mut self,
        sides: Sides,
        columns: &[ColumnPair],
        matches: &Matches,
        rows: usize,
    ) -> Step {
        if Side::BOTH
            .iter()
            .any(|side| matches.alone(*side).is_empty())
        {
            return Step::Done;
        }
        for side in Side::BOTH {
            let (all, done) = (matches.alone(side), &mut self.done[side.index()]);
            let from = *done;
            let until = all.len().min(from.saturating_add(rows));
            if from < until {
                *done = until;
                for row in &all[from..until] {
                    self.look(sides, columns, (side, *row));
                }
                return Step::More;
            }
        }
        Step::Done
    }

    fn look(&mut self, sides: Sides, columns: &[ColumnPair], (side, row): (Side, u32)) {
        let of = |row: u32| (Side::First, row as usize);
        let hash = |place| Likeness::PLAIN.hash(sides, columns, place);
        let place = (side, row as usize);
        let is_same =
            |(first, _): &(u32, u32)| Likeness::PLAIN.is_same(sides, columns, [of(*first), place]);
        if side == Side::First {
            let rehash = |(first, _): &(u32, u32)| hash(of(*first));
            let entry = self.left.entry(hash(place), is_same, rehash);
            entry.or_insert((row, 0)).get_mut().1 += 1;
        } else if let Some((_, left)) = self.left.find_mut(hash(place), is_same)
            && *left > 0
        {
            *left -= 1;
            self.found += 1;
        }
    }
}
