//! What a person should know about a sheet, collected while it is read.

use compare_core::{Cells, Lines, Note, Places, letters};
use quick_xml::events::BytesStart;

use super::cell::Odd;
use super::rows::{Address, MOST_COLUMNS};
use crate::fault::Fault;
use crate::xml::{attribute, is_on};

#[derive(Default)]
pub struct Unusual {
    /// The current row is hidden, and no value was seen in it yet.
    pub is_row_hidden: bool,
    hidden_rows: Lines,
    /// The first and the last column of every hidden range, counted from 1.
    hidden_columns: Vec<[usize; 2]>,
    pub merged: Places,
    no_result: Places,
    unreadable: Places,
    unknown_formats: Places,
}

impl Unusual {
    pub fn add(&mut self, odd: Odd, address: Address) {
        let places = match odd {
            Odd::NoResult => &mut self.no_result,
            Odd::Unreadable => &mut self.unreadable,
            Odd::UnknownFormat => &mut self.unknown_formats,
        };
        places.add_with(|| address.name());
    }

    /// A row counts once, and only when it has a value.
    pub fn see_value(&mut self, row: u32) {
        if std::mem::take(&mut self.is_row_hidden) {
            self.hidden_rows.add(row);
        }
    }

    pub fn add_columns(&mut self, element: &BytesStart) -> Result<(), Fault> {
        let is_hidden = attribute(element, "hidden")?;
        // More ranges than columns are no work of a person, and each of them would cost time.
        let is_room = self.hidden_columns.len() < MOST_COLUMNS as usize;
        if is_room && is_hidden.is_some_and(|value| is_on(&value)) {
            let column = |name| -> Result<usize, Fault> {
                let number = attribute(element, name)?.unwrap_or_default();
                number.trim().parse().map_err(|_| Fault::Damaged)
            };
            self.hidden_columns.push([column("min")?, column("max")?]);
        }
        Ok(())
    }

    pub fn into_notes(self, cells: &Cells, repeated: Places) -> Vec<Note> {
        let hidden_columns = self.used_hidden_columns(cells);
        let mut notes = Vec::new();
        if !self.hidden_rows.is_empty() {
            notes.push(Note::HiddenRows(self.hidden_rows));
        }
        for (places, note) in [
            (hidden_columns, Note::HiddenColumns as fn(Places) -> Note),
            (self.merged, Note::MergedCells),
            (self.no_result, Note::NoResult),
            (self.unreadable, Note::UnreadableCells),
            (self.unknown_formats, Note::UnknownFormats),
            (repeated, Note::RepeatedCells),
        ] {
            if !places.is_empty() {
                notes.push(note(places));
            }
        }
        notes
    }

    fn used_hidden_columns(&self, cells: &Cells) -> Places {
        let mut places = Places::default();
        for (column, number) in cells.columns().iter().zip(1..) {
            let is_in = |range: &[usize; 2]| range[0] <= number && number <= range[1];
            if !column.is_empty() && self.hidden_columns.iter().any(is_in) {
                places.add_with(|| letters(number - 1));
            }
        }
        places
    }
}
