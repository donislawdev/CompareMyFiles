//! Which columns agree in rows that belong together, learned from a few of them. The balance of an
//! account is another one in every row below a new payment, so it says nothing there.

use alloc::vec::Vec;

use super::alike::{Pair, pair_of};
use super::signs::Look;
use crate::{ColumnPair, Sides};

/// With fewer pairs than this nothing is learned.
const PAIRS: usize = 10;

/// What the pairs say about the columns.
pub enum Learned {
    /// There are too few of them.
    Nothing,
    /// At least half of the columns agree in most of the pairs, each looked at like this.
    Columns(Vec<(ColumnPair, Look)>),
    /// Fewer do, so no row can be known by them.
    TooFew,
}

pub fn learn(sides: Sides, columns: &[ColumnPair], pairs: &[[u32; 2]]) -> Learned {
    if pairs.len() < PAIRS {
        return Learned::Nothing;
    }
    let look_at = |column: &ColumnPair| {
        let (mut texts, mut values) = (0, 0);
        for [first, second] in pairs {
            let one = sides.first.cell(column.first, *first as usize);
            let other = sides.second.cell(column.second, *second as usize);
            match pair_of(sides.plan, one, other) {
                Pair::BothEmpty | Pair::SameText => texts += 1,
                Pair::SameValue => values += 1,
                Pair::Different => {}
            }
        }
        if texts * 2 > pairs.len() {
            Some((*column, Look::Texts))
        } else if (texts + values) * 2 > pairs.len() {
            Some((*column, Look::Values))
        } else {
            None
        }
    };
    let agreeing: Vec<(ColumnPair, Look)> = columns.iter().filter_map(look_at).collect();
    if agreeing.len() * 2 >= columns.len() {
        Learned::Columns(agreeing)
    } else {
        Learned::TooFew
    }
}
