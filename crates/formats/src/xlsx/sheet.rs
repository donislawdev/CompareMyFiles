//! The cells of one sheet, read from its XML step by step.

use std::collections::HashMap;

use compare_core::{Cell, Cells, Note};
use quick_xml::events::{BytesStart, Event};

use super::cell::{Shared, Stored};
use super::rows::{Address, Order, Rows};
use super::texts::TextLetters;
use super::unusual::Unusual;
use crate::fault::Fault;
use crate::xml::{Xml, add_text, attribute, is_on};

pub struct SheetReader {
    xml: Xml,
    sheet: Sheet,
}

pub enum Found {
    More,
    /// The cells are not in order. The sheet has to be read again and wait for all of them.
    Disorder,
    Done,
}

struct Sheet {
    shared: Shared,
    rows: Rows,
    /// Where the next cell is when it does not say it.
    next: Address,
    inside: Inside,
    /// The cell whose end did not come yet.
    cell: Stored,
    /// The text of a cell that has it in itself.
    letters: TextLetters,
    /// The value of the cell in the form in which it is compared.
    value: String,
    /// The cells with formulas that more cells use, by the numbers of the formulas.
    formulas: HashMap<String, Address>,
    seen: Unusual,
}

/// Which element the reader is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    /// Of nothing with cells.
    Sheet,
    /// Between them.
    Rows,
    Cell,
    Value,
    Formula,
}

impl SheetReader {
    /// Reads the rows from this one on.
    pub fn new(xml: Xml, shared: Shared, from: u32, are_waiting: bool) -> Self {
        let sheet = Sheet {
            shared,
            rows: Rows::new(from, are_waiting),
            next: Address { row: 0, column: 0 },
            inside: Inside::Sheet,
            cell: Stored::default(),
            letters: TextLetters::default(),
            value: String::new(),
            formulas: HashMap::new(),
            seen: Unusual::default(),
        };
        Self { xml, sheet }
    }

    /// For the one who has to read the sheet again.
    pub fn take_shared(&mut self) -> Shared {
        std::mem::take(&mut self.sheet.shared)
    }

    /// Takes about this many elements.
    pub fn step(&mut self, elements: usize) -> Result<Found, Fault> {
        for _ in 0..elements {
            let event = self.xml.next()?;
            if matches!(event, Event::Eof) {
                return Ok(Found::Done);
            }
            if self.sheet.take(&event)? == Order::Broken {
                return Ok(Found::Disorder);
            }
        }
        Ok(Found::More)
    }

    /// The cells, and what a person should know about them.
    pub fn finish(self) -> Result<(Cells, Vec<Note>), Fault> {
        let (cells, repeated) = self.sheet.rows.finish()?;
        let notes = self.sheet.seen.into_notes(&cells, repeated);
        Ok((cells, notes))
    }
}

impl Sheet {
    fn take(&mut self, event: &Event) -> Result<Order, Fault> {
        match (event, self.inside) {
            (Event::Start(element), _) => return self.open(element, event, false),
            (Event::Empty(element), _) => return self.open(element, event, true),
            (Event::End(element), _) => return self.close(element.local_name().as_ref(), event),
            (_, Inside::Value) => add_text(event, &mut self.cell.text)?,
            (_, Inside::Formula) => add_text(event, &mut self.cell.formula)?,
            (_, Inside::Cell) => self.letters.take(event, &mut self.cell.text)?,
            _ => {}
        }
        Ok(Order::Kept)
    }

    /// Goes into an element, or past it when there is nothing in it.
    fn open(
        &mut self,
        element: &BytesStart,
        event: &Event,
        is_empty: bool,
    ) -> Result<Order, Fault> {
        let inside = match (element.local_name().as_ref(), self.inside) {
            ("sheetData", Inside::Sheet) => Inside::Rows,
            ("c", Inside::Rows) => {
                self.open_cell(element)?;
                if is_empty {
                    return self.end_cell();
                }
                Inside::Cell
            }
            ("v", Inside::Cell) => {
                self.cell.has_value = true;
                Inside::Value
            }
            ("f", Inside::Cell) => {
                self.open_formula(element)?;
                Inside::Formula
            }
            ("row", Inside::Rows) => {
                self.open_row(element)?;
                Inside::Rows
            }
            ("col", Inside::Sheet) => {
                self.seen.add_columns(element)?;
                Inside::Sheet
            }
            ("mergeCell", Inside::Sheet) => {
                self.add_merged(element)?;
                Inside::Sheet
            }
            (_, Inside::Cell) => {
                self.letters.take(event, &mut self.cell.text)?;
                Inside::Cell
            }
            (_, inside) => inside,
        };
        if !is_empty {
            self.inside = inside;
        }
        Ok(Order::Kept)
    }

    fn close(&mut self, name: &str, event: &Event) -> Result<Order, Fault> {
        match (name, self.inside) {
            ("sheetData", Inside::Rows) => self.inside = Inside::Sheet,
            ("v", Inside::Value) | ("f", Inside::Formula) => self.inside = Inside::Cell,
            ("c", Inside::Cell) => {
                self.inside = Inside::Rows;
                return self.end_cell();
            }
            (_, Inside::Cell) => self.letters.take(event, &mut self.cell.text)?,
            _ => {}
        }
        Ok(Order::Kept)
    }

    /// A row that does not say its number is the one after the last.
    fn open_row(&mut self, element: &BytesStart) -> Result<(), Fault> {
        let row = match attribute(element, "r")? {
            Some(row) => row.trim().parse().map_err(|_| Fault::Damaged)?,
            None => self.next.row + 1,
        };
        self.next = Address { row, column: 0 };
        if !self.next.is_in_sheet() {
            return Err(Fault::Damaged);
        }
        let is_hidden = attribute(element, "hidden")?;
        self.seen.is_row_hidden = is_hidden.is_some_and(|value| is_on(&value));
        Ok(())
    }

    fn open_cell(&mut self, element: &BytesStart) -> Result<(), Fault> {
        self.letters = TextLetters::default();
        self.next = self.cell.open(element)?.unwrap_or(self.next);
        if self.next.is_in_sheet() {
            Ok(())
        } else {
            Err(Fault::Damaged)
        }
    }

    /// A formula of many cells stands only in the first of them. The others give its number.
    fn open_formula(&mut self, element: &BytesStart) -> Result<(), Fault> {
        self.cell.has_formula = true;
        if let Some(number) = attribute(element, "si")? {
            let first = self.formulas.entry(number.into_owned());
            self.cell.formula_of = Some(*first.or_insert(self.next));
        }
        Ok(())
    }

    fn end_cell(&mut self) -> Result<Order, Fault> {
        let address = self.next;
        self.next.column += 1;
        if !self.rows.is_data(address) {
            return Ok(Order::Kept);
        }
        let (kind, odd) = self.cell.read(&self.shared, &mut self.value);
        if let Some(odd) = odd {
            self.seen.add(odd, address);
        }
        if !self.value.is_empty() {
            self.seen.see_value(address.row);
        }
        let text = &self.value;
        Ok(self.rows.put(address, Cell { text, kind })?)
    }

    /// An area that ends above the data says nothing about it.
    fn add_merged(&mut self, element: &BytesStart) -> Result<(), Fault> {
        let area = attribute(element, "ref")?.unwrap_or_default();
        let end = area.rsplit(':').next().and_then(Address::read);
        if end.is_some_and(|end| self.rows.is_data(end)) {
            self.seen.merged.add_with(|| area.into_owned());
        }
        Ok(())
    }
}
