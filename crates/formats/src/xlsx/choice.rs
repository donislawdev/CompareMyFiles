//! Which sheet of a workbook is compared. A person says it, or only one of them has values.

use compare_core::{Note, ReadProblem, Step, is_same_name};
use quick_xml::events::Event;

use super::IN_STEP;
use super::book::{Book, Sheet};
use crate::fault::Fault;
use crate::package::Package;
use crate::xml::Xml;

pub struct Choice {
    /// Known from the start, because a person said its name.
    said: Option<usize>,
    /// The sheets with values among those before this one.
    full: Vec<usize>,
    next: usize,
    open: Option<Probe>,
}

impl Choice {
    /// # Errors
    /// `NoSuchSheet`, and `Empty` when the workbook has nothing but charts.
    pub fn new(book: &Book, name: Option<&str>) -> Result<Self, ReadProblem> {
        if book.sheets.is_empty() {
            return Err(ReadProblem::Empty);
        }
        let said = name.map(|name| find(&book.sheets, name)).transpose()?;
        Ok(Self {
            said,
            full: Vec::new(),
            next: 0,
            open: None,
        })
    }

    /// Looks for the first value of the next sheet.
    pub fn step(&mut self, package: &Package, book: &Book) -> Result<Step, ReadProblem> {
        let Some(sheet) = book.sheets.get(self.next) else {
            return Ok(Step::Done);
        };
        if self.said.is_some() {
            return Ok(Step::Done);
        }
        let probe = match &mut self.open {
            Some(probe) => probe,
            none => none.insert(Probe::new(package, sheet)?),
        };
        let found = probe.step().map_err(|fault| fault.in_part(&sheet.part))?;
        if let Some(has_value) = found {
            if has_value {
                self.full.push(self.next);
            }
            self.next += 1;
            self.open = None;
        }
        Ok(Step::More)
    }

    /// The chosen sheet with what a person should know about the choice.
    ///
    /// # Errors
    /// `UnclearSheet` when more than one could be meant.
    pub fn finish(&self, book: &Book) -> Result<(usize, Vec<Note>), ReadProblem> {
        if let Some(said) = self.said {
            return Ok((said, Vec::new()));
        }
        let is_hidden = |sheet: usize| book.sheets[sheet].is_hidden;
        let visible: Vec<usize> = self
            .full
            .iter()
            .copied()
            .filter(|&sheet| !is_hidden(sheet))
            .collect();
        let chosen = match (&visible[..], &self.full[..]) {
            // Whether an empty sheet can be compared is not decided here.
            (_, []) => 0,
            (&[only], _) | ([], &[only]) => only,
            _ => {
                let sheets = names(book, &self.full);
                return Err(ReadProblem::UnclearSheet { sheets });
            }
        };
        let mut others = self.full.clone();
        others.retain(|&sheet| sheet != chosen);
        let mut notes = Vec::new();
        if is_hidden(chosen) {
            notes.push(Note::HiddenSheet);
        }
        if !others.is_empty() {
            notes.push(Note::OtherSheets(names(book, &others)));
        }
        Ok((chosen, notes))
    }
}

fn names(book: &Book, sheets: &[usize]) -> Vec<String> {
    let name = |&sheet: &usize| book.sheets[sheet].name.clone();
    sheets.iter().map(name).collect()
}

/// The sheet with exactly this name, or the only one with it apart from letter case.
fn find(sheets: &[Sheet], name: &str) -> Result<usize, ReadProblem> {
    if let Some(exact) = sheets.iter().position(|sheet| sheet.name == name) {
        return Ok(exact);
    }
    let mut like = (0..sheets.len()).filter(|&sheet| is_same_name(&sheets[sheet].name, name));
    match (like.next(), like.next()) {
        (Some(only), None) => Ok(only),
        _ => Err(ReadProblem::NoSuchSheet {
            name: name.to_owned(),
            sheets: sheets.iter().map(|sheet| sheet.name.clone()).collect(),
        }),
    }
}

/// Looks whether a sheet has any value.
struct Probe {
    xml: Xml,
    /// Inside of an element that holds a value, a formula or a text.
    is_value: bool,
    is_among_cells: bool,
}

impl Probe {
    fn new(package: &Package, sheet: &Sheet) -> Result<Self, ReadProblem> {
        Ok(Self {
            xml: Xml::new(package.part(&sheet.part)?),
            is_value: false,
            is_among_cells: false,
        })
    }

    /// The answer, or nothing when the sheet goes on.
    fn step(&mut self) -> Result<Option<bool>, Fault> {
        for _ in 0..IN_STEP {
            match self.xml.next()? {
                Event::Start(element) => match element.local_name().as_ref() {
                    "sheetData" => self.is_among_cells = true,
                    "v" | "f" | "t" => self.is_value = self.is_among_cells,
                    _ => {}
                },
                Event::End(element) => match element.local_name().as_ref() {
                    // What stands behind the cells has no values.
                    "sheetData" => return Ok(Some(false)),
                    _ => self.is_value = false,
                },
                Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) if self.is_value => {
                    return Ok(Some(true));
                }
                Event::Eof => return Ok(Some(false)),
                _ => {}
            }
        }
        Ok(None)
    }
}
