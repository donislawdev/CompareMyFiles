//! Workbooks of Excel: XLSX and XLSM.
//!
//! A reader of our own, because the ready ones leave out in silence what a person should know about:
//! hidden rows, a cell that leads to a text that is not there, a formula without its result.

mod book;
mod cell;
mod choice;
mod moment;
mod number;
mod rows;
mod sheet;
mod styles;
mod texts;
mod unusual;

use compare_core::{Note, ReadProblem, Step};

use crate::package::Package;
use crate::table::{Rules, table};
use crate::xml::Xml;
use crate::{File, Form, Header, InputSpec, Layout};
use book::Book;
use cell::Shared;
use choice::Choice;
use sheet::{Found, SheetReader};
use styles::Styles;
use texts::TextsReader;

/// Elements in one step. It takes a few thousandths of a second.
const IN_STEP: usize = 50_000;

/// A workbook under way, from its bytes to the table in one of its sheets.
pub struct Workbook {
    spec: InputSpec,
    package: Package,
    book: Book,
    /// The sheet that is read, once it is chosen.
    sheet: usize,
    notes: Vec<Note>,
    stage: Stage,
}

enum Stage {
    Choosing(Choice),
    Texts(TextsReader),
    Cells(Box<SheetReader>),
}

impl Workbook {
    /// # Errors
    /// The reason why it is no workbook, or cannot be opened, or has no such sheet.
    pub fn open(bytes: Vec<u8>, spec: InputSpec) -> Result<Self, ReadProblem> {
        let package = Package::open(bytes)?;
        let book = Book::open(&package)?;
        let choice = Choice::new(&book, spec.sheet.as_deref())?;
        Ok(Self {
            spec,
            package,
            book,
            sheet: 0,
            notes: Vec::new(),
            stage: Stage::Choosing(choice),
        })
    }

    /// Does a piece of the work.
    ///
    /// # Errors
    /// The reason why there is no table, or which sheets there are to choose from.
    pub fn step(&mut self) -> Result<Step, ReadProblem> {
        match &mut self.stage {
            Stage::Choosing(choice) => {
                if choice.step(&self.package, &self.book)? == Step::Done {
                    (self.sheet, self.notes) = choice.finish(&self.book)?;
                    self.stage = self.after_choice()?;
                }
            }
            Stage::Texts(texts) => {
                let step = texts.step(IN_STEP);
                let place = self.book.texts.as_deref().unwrap_or_default();
                if step.map_err(|fault| fault.in_part(place))? == Step::Done {
                    let shared = Shared {
                        texts: texts.finish(),
                        styles: self.styles()?,
                        is_1904: self.book.is_1904,
                    };
                    self.stage = self.cells(shared, false)?;
                }
            }
            Stage::Cells(cells) => {
                let place = &self.book.sheets[self.sheet].part;
                match cells.step(IN_STEP).map_err(|fault| fault.in_part(place))? {
                    Found::More => {}
                    Found::Disorder => {
                        let shared = cells.take_shared();
                        self.stage = self.cells(shared, true)?;
                    }
                    Found::Done => return Ok(Step::Done),
                }
            }
        }
        Ok(Step::More)
    }

    /// The table, once every step is done.
    ///
    /// # Errors
    /// The reason why there is no table in the sheet.
    pub fn finish(self) -> Result<File, ReadProblem> {
        let Stage::Cells(cells) = self.stage else {
            return Err(ReadProblem::Empty);
        };
        let place = &self.book.sheets[self.sheet];
        let (cells, about_cells) = cells.finish().map_err(|fault| fault.in_part(&place.part))?;
        let rules = Rules {
            header: self.spec.header,
            is_list: self.spec.is_list,
            table_below: None,
        };
        let mut notes = self.notes;
        let (table, names) = table(cells, rules, &mut notes)?;
        notes.extend(about_cells);
        notes.extend(names);
        let layout = Layout {
            header: self.spec.header,
            form: Form::Sheet {
                name: place.name.clone(),
            },
        };
        Ok(File {
            table,
            notes,
            layout,
        })
    }

    fn after_choice(&self) -> Result<Stage, ReadProblem> {
        if let Some(texts) = &self.book.texts {
            let xml = Xml::new(self.package.part(texts)?);
            return Ok(Stage::Texts(TextsReader::new(xml)));
        }
        let shared = Shared {
            styles: self.styles()?,
            is_1904: self.book.is_1904,
            ..Shared::default()
        };
        self.cells(shared, false)
    }

    fn styles(&self) -> Result<Styles, ReadProblem> {
        let Some(place) = &self.book.styles else {
            return Ok(Styles::default());
        };
        let mut xml = Xml::new(self.package.small_part(place)?);
        Styles::read(&mut xml).map_err(|fault| fault.in_part(place))
    }

    fn cells(&self, shared: Shared, are_waiting: bool) -> Result<Stage, ReadProblem> {
        let from = match self.spec.header {
            Header::In(row) => row,
            Header::First | Header::Absent => 1,
        };
        let xml = Xml::new(self.package.part(&self.book.sheets[self.sheet].part)?);
        let reader = SheetReader::new(xml, shared, from, are_waiting);
        Ok(Stage::Cells(Box::new(reader)))
    }
}
