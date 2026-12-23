//! Finds the row of a file that has a value in one column, however the value is written.

use hashbrown::HashTable;

use crate::Table;
use crate::sample::hash;
use crate::value::{Exact, NOTATIONS, Value};

/// The first row with each value.
#[derive(Default)]
pub struct ValueIndex {
    /// Values that are the same in both notations, which is almost all of them.
    clear: HashTable<u32>,
    /// The others, for each notation.
    unclear: [HashTable<u32>; 2],
}

impl ValueIndex {
    pub fn add(&mut self, table: &Table, column: usize, row: u32) {
        let Some(value) = Value::read(table.cell(column, row as usize)) else {
            return;
        };
        for (exact, notations) in value.readings() {
            let notation = notations[0];
            let index = match notations {
                [_] => &mut self.unclear[notation],
                _ => &mut self.clear,
            };
            if find(index, table, column, notation, exact).is_none() {
                let hash_of = |&row: &u32| hash(&read(table, column, row, notation));
                index.insert_unique(hash(&Some(exact)), row, hash_of);
            }
        }
    }

    /// The row with this value, for each notation this file can have.
    pub fn find(&self, table: &Table, column: usize, exact: Exact) -> [Option<u32>; 2] {
        let clear = find(&self.clear, table, column, NOTATIONS[0], exact);
        NOTATIONS.map(|notation| {
            clear.or_else(|| find(&self.unclear[notation], table, column, notation, exact))
        })
    }
}

fn find(
    index: &HashTable<u32>,
    table: &Table,
    column: usize,
    notation: usize,
    exact: Exact,
) -> Option<u32> {
    let is_same = |&row: &u32| read(table, column, row, notation) == Some(exact);
    index.find(hash(&Some(exact)), is_same).copied()
}

fn read(table: &Table, column: usize, row: u32, notation: usize) -> Option<Exact> {
    Value::read(table.cell(column, row as usize))?.exact(notation)
}
