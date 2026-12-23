//! A few rows that stand for a whole table, the same ones every time.

use alloc::vec::Vec;
use core::hash::{BuildHasher, Hash};

use foldhash::fast::FixedState;

use crate::matches::number;

/// At most this many of all the rows, spread over the table. Within its part of the table each
/// one stands in another place, because data often repeats itself every ten or hundred rows.
pub fn spread(all: usize, wanted: usize) -> impl Iterator<Item = usize> {
    let taken = all.min(wanted);
    // `part * all / taken` without a number too large for 32 bits.
    let start = move |part: usize| part * (all / taken) + part * (all % taken) / taken;
    (0..taken).map(move |part| {
        let (from, until) = (start(part), start(part + 1));
        from + place(part, until - from) as usize
    })
}

/// Where in a part of this length its row stands. Counted in 32 bits, so that the page looks at
/// the same rows as the program.
fn place(part: usize, length: usize) -> u32 {
    (number(part).wrapping_mul(0x9E37_79B1) >> 7) % number(length)
}

/// The hash of one value. Its seed is fixed, so the work is the same every time.
pub fn hash<T: Hash + ?Sized>(value: &T) -> u64 {
    FixedState::default().hash_one(value)
}

/// The same for a value where an empty one has to be told apart. It gives 0.
pub fn hash_or_zero(cell: &str) -> u64 {
    if cell.trim().is_empty() {
        0
    } else {
        hash(cell).max(1)
    }
}

/// Up to this many things, taken evenly from all of them and in their order.
pub fn thinned<T: Copy>(all: &[T], wanted: usize) -> Vec<T> {
    let step = all.len().div_ceil(wanted).max(1);
    all.iter().step_by(step).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_spread_over_the_table_and_do_not_keep_a_rhythm() {
        assert_eq!(spread(0, 5).count(), 0);
        assert!(spread(7, 9).eq(0..7));
        let rows: Vec<usize> = spread(1_000_000, 1000).collect();
        assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
        let in_rhythm = rows.iter().filter(|row| **row % 100 == 0).count();
        assert!(in_rhythm < 50, "{in_rhythm} of 1000 rows are full hundreds");
        assert!(rows[0] < 1000 && rows[999] >= 999_000);
    }
}
