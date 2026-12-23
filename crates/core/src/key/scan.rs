//! One column looked at as the key: which rows does it lead to exactly one row of the other
//! file?

use alloc::vec;
use alloc::vec::Vec;

use hashbrown::HashTable;

use crate::matching::{NONE, number};
use crate::sample::hash;
use crate::{ColumnPair, Side, Step, Table};

/// Counts the values of the rows looked at in both whole files. A value has to be found once in
/// each of them, or it does not say which rows belong together.
pub struct Scan {
    pub pair: ColumnPair,
    /// The file the rows looked at are from.
    asked: Side,
    /// Numbers of `values`, found by the hash of the value.
    index: HashTable<u32>,
    values: Vec<Value>,
    looked_at: usize,
    /// Rows of the asked file and of the other one that are already counted.
    counted: [usize; 2],
}

struct Value {
    /// Which of the rows looked at has it.
    place: u32,
    row: u32,
    partner: u32,
    /// How often each file has it, in the order of `counted`.
    found: [u8; 2],
}

impl Scan {
    pub fn new(tables: [&Table; 2], pair: ColumnPair, asked: Side, rows: &[u32]) -> Self {
        let table = tables[asked.index()];
        let cell = |row: u32| table.cell(pair.of(asked), row as usize);
        let mut index = HashTable::with_capacity(rows.len());
        let mut values: Vec<Value> = Vec::with_capacity(rows.len());
        for (place, &row) in (0..).zip(rows) {
            let text = cell(row);
            let same = |&other: &u32| cell(values[other as usize].row) == text;
            if text.trim().is_empty() || index.find(hash(text), same).is_some() {
                continue;
            }
            index.insert_unique(hash(text), number(values.len()), |&other| {
                hash(cell(values[other as usize].row))
            });
            values.push(Value {
                place,
                row,
                partner: NONE,
                found: [0; 2],
            });
        }
        Self {
            pair,
            asked,
            index,
            values,
            looked_at: rows.len(),
            counted: [0; 2],
        }
    }

    /// Counts about this many rows more. It is done early when the column repeats its values too
    /// often to be a key.
    pub fn step(&mut self, tables: [&Table; 2], rows: usize) -> Step {
        if !self.can_be_key() {
            return Step::Done;
        }
        let sides = [self.asked, self.asked.other()];
        for (file, side) in sides.into_iter().enumerate() {
            let from = self.counted[file];
            let until = tables[side.index()].rows().min(from.saturating_add(rows));
            if from < until {
                self.count(tables, file, side, from..until);
                self.counted[file] = until;
                return Step::More;
            }
        }
        Step::Done
    }

    fn count(
        &mut self,
        tables: [&Table; 2],
        file: usize,
        side: Side,
        rows: core::ops::Range<usize>,
    ) {
        let (asked, other) = (tables[self.asked.index()], tables[side.index()]);
        let (known, column) = (self.pair.of(self.asked), self.pair.of(side));
        for row in rows {
            let text = other.cell(column, row);
            let same = |&at: &u32| asked.cell(known, self.values[at as usize].row as usize) == text;
            if let Some(&at) = self.index.find(hash(text), same) {
                let value = &mut self.values[at as usize];
                value.found[file] = value.found[file].saturating_add(1);
                value.partner = number(row);
            }
        }
    }

    /// Whether half of the rows looked at can still lead to one row.
    fn can_be_key(&self) -> bool {
        let repeats = |value: &&Value| value.found.iter().any(|&times| times > 1);
        let repeated = self.values.iter().filter(repeats).count();
        (self.values.len() - repeated) * 2 >= self.looked_at
    }

    /// The row of the other file for each of the rows looked at, or `NONE`. Nothing when the
    /// column repeats its values too often.
    pub fn finish(self) -> Option<Vec<u32>> {
        if !self.can_be_key() {
            return None;
        }
        let mut partners = vec![NONE; self.looked_at];
        for value in self.values.iter().filter(|value| value.found == [1, 1]) {
            partners[value.place as usize] = value.partner;
        }
        Some(partners)
    }
}
