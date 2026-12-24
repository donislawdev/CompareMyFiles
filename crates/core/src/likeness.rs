//! When cells that have to agree count as the same: as texts, as values, or as texts in which some
//! differences do not count.

use alloc::vec::Vec;
use core::hash::{BuildHasher, Hash, Hasher};

use foldhash::fast::FixedState;

use crate::fold;
use crate::plan::Place;
use crate::reason::ReasonSet;
use crate::value::{Exact, Value};
use crate::{Cell, ColumnPair, Side, Sides};

/// How each of some columns is read in the two files, or nothing for one compared as text.
pub type ColumnWays = Vec<Option<[usize; 2]>>;

/// The plain one is the default: only the same text is the same.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Likeness {
    /// Empty when no column is read as a value.
    pub ways: ColumnWays,
    /// Differences between two texts that do not count.
    pub ignored: ReasonSet,
}

impl Likeness {
    pub const PLAIN: Self = Self {
        ways: Vec::new(),
        ignored: ReasonSet::EMPTY,
    };

    pub fn is_plain(&self) -> bool {
        self.ways.is_empty() && self.ignored == ReasonSet::EMPTY
    }

    /// The hash only points at a candidate. The cells are always compared as well. Its seed is
    /// fixed, so the work is the same every time.
    pub fn hash<'a>(&self, sides: Sides<'a>, columns: &'a [ColumnPair], (side, row): Place) -> u64 {
        let mut hasher = FixedState::default().build_hasher();
        if self.is_plain() {
            // A text ends with a mark of its own here, so "a" and "bc" are not "ab" and "c".
            let texts = sides.texts(columns, side, row);
            texts.for_each(|text| text.hash(&mut hasher));
            return hasher.finish();
        }
        for (column, cell) in sides.cells(columns, side, row).enumerate() {
            match self.value(column, side, cell) {
                Some(value) => value.hash(&mut hasher),
                None => fold::hash(cell.text, self.ignored, &mut hasher),
            }
        }
        hasher.finish()
    }

    pub fn is_same<'a>(
        &self,
        sides: Sides<'a>,
        columns: &'a [ColumnPair],
        places: [Place; 2],
    ) -> bool {
        if self.is_plain() {
            let [one, other] = places.map(|(side, row)| sides.texts(columns, side, row));
            return one.eq(other);
        }
        let [one, other] = places.map(|(side, row)| sides.cells(columns, side, row));
        let mut cells = one.zip(other).enumerate();
        cells.all(|(column, (one, other))| {
            let value = |cell, place: Place| self.value(column, place.0, cell);
            match (value(one, places[0]), value(other, places[1])) {
                (Some(one), Some(other)) => one == other,
                (None, None) => {
                    let (one, other) = (one.text, other.text);
                    one == other || fold::is_same(one, other, self.ignored)
                }
                _ => false,
            }
        })
    }

    fn value(&self, column: usize, side: Side, cell: Cell) -> Option<Exact> {
        let way = self.ways.get(column).copied().flatten()?;
        Value::read(cell)?.exact(way[side.index()])
    }
}
