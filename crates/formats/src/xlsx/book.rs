//! What a workbook has inside: its sheets, and the parts with texts and formats that they share.

use std::collections::BTreeMap;

use compare_core::{Kind, ReadProblem};
use quick_xml::events::Event;

use crate::fault::Fault;
use crate::package::Package;
use crate::xml::{Xml, attribute, is_on};

const USUAL_PLACE: &str = "xl/workbook.xml";

#[derive(Debug)]
pub struct Book {
    pub sheets: Vec<Sheet>,
    /// Days are counted from 1904, as in Excel for old Macs.
    pub is_1904: bool,
    pub texts: Option<String>,
    pub styles: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub name: String,
    pub part: String,
    pub is_hidden: bool,
}

/// Where a part leads to, by the names it uses for the other parts.
/// They are in order, so a file with two parts of one kind is read the same way every time.
struct Relations(BTreeMap<String, Relation>);

struct Relation {
    /// The last word of the type, which is the same in both variants of the format.
    kind: String,
    target: String,
}

impl Book {
    pub fn open(package: &Package) -> Result<Self, ReadProblem> {
        let place = main_part(package)?;
        let relations = Relations::of(package, &place)?;
        let mut book = Self {
            sheets: Vec::new(),
            is_1904: false,
            texts: relations.first("sharedStrings"),
            styles: relations.first("styles"),
        };
        book.read(&mut Xml::new(package.small_part(&place)?), &relations)
            .map_err(|fault| fault.in_part(&place))?;
        Ok(book)
    }

    fn read(&mut self, xml: &mut Xml, relations: &Relations) -> Result<(), Fault> {
        loop {
            let event = xml.next()?;
            let element = match &event {
                Event::Start(element) | Event::Empty(element) => element,
                Event::Eof => return Ok(()),
                _ => continue,
            };
            match element.local_name().as_ref() {
                "workbookPr" => {
                    let is_1904 = attribute(element, "date1904")?;
                    self.is_1904 = is_1904.is_some_and(|value| is_on(&value));
                }
                "sheet" => {
                    let id = attribute(element, "id")?.unwrap_or_default();
                    let name = attribute(element, "name")?.unwrap_or_default().into_owned();
                    let Some(relation) = relations.0.get(id.as_ref()) else {
                        return Err(ReadProblem::MissingPart { part: name }.into());
                    };
                    // A sheet with nothing but a chart has no cells.
                    if relation.kind == "worksheet" {
                        let state = attribute(element, "state")?;
                        self.sheets.push(Sheet {
                            name,
                            part: relation.target.clone(),
                            is_hidden: state.is_some_and(|state| state != "visible"),
                        });
                    }
                }
                _ => {}
            }
        }
    }
}

/// The part with the list of the sheets.
///
/// # Errors
/// `Unsupported` when the package is something else than a workbook.
fn main_part(package: &Package) -> Result<String, ReadProblem> {
    let relations = Relations::of(package, "")?;
    let place = relations
        .first("officeDocument")
        .unwrap_or_else(|| USUAL_PLACE.to_owned());
    let is_in = |folder: &str| place.starts_with(folder);
    let kind = if package.has("mimetype") && package.has("content.xml") {
        open_document(package)?
    } else if is_in("word/") {
        Kind::Document
    } else if is_in("ppt/") {
        Kind::Slides
    } else if place.ends_with(".bin") {
        Kind::BinaryWorkbook
    } else if package.has("[Content_Types].xml") || package.has(&place) {
        return Ok(place);
    } else {
        Kind::Packed
    };
    Err(ReadProblem::Unsupported(kind))
}

/// What kind of a file LibreOffice saved.
fn open_document(package: &Package) -> Result<Kind, ReadProblem> {
    use std::io::Read;

    let mut kind = String::new();
    let mut part = package.part("mimetype")?.take(100);
    let is_read = part.read_to_string(&mut kind).is_ok();
    Ok(match kind.trim().rsplit('.').next() {
        Some("spreadsheet" | "spreadsheet-template") if is_read => Kind::OpenSpreadsheet,
        Some("text") if is_read => Kind::Document,
        Some("presentation") if is_read => Kind::Slides,
        _ => Kind::Packed,
    })
}

impl Relations {
    /// A part has them in a part of their own, and none when that is not there.
    fn of(package: &Package, part: &str) -> Result<Self, ReadProblem> {
        let (folder, name) = part.rsplit_once('/').unwrap_or(("", part));
        let slash = if folder.is_empty() { "" } else { "/" };
        let place = format!("{folder}{slash}_rels/{name}.rels");
        if !package.has(&place) {
            return Ok(Self(BTreeMap::new()));
        }
        Self::read(&mut Xml::new(package.small_part(&place)?), folder)
            .map_err(|fault| fault.in_part(&place))
    }

    fn read(xml: &mut Xml, folder: &str) -> Result<Self, Fault> {
        let mut all = BTreeMap::new();
        loop {
            let event = xml.next()?;
            let element = match &event {
                Event::Start(element) | Event::Empty(element) => element,
                Event::Eof => return Ok(Self(all)),
                _ => continue,
            };
            if element.local_name().as_ref() != "Relationship" {
                continue;
            }
            let said = |name| -> Result<String, Fault> {
                Ok(attribute(element, name)?.unwrap_or_default().into_owned())
            };
            let (id, kind, target) = (said("Id")?, said("Type")?, said("Target")?);
            let relation = Relation {
                kind: kind.rsplit('/').next().unwrap_or_default().to_owned(),
                target: path(folder, &target),
            };
            all.insert(id, relation);
        }
    }

    /// The part of this kind. A workbook in order has only one of those that are looked for.
    fn first(&self, kind: &str) -> Option<String> {
        let mut found = self.0.values().filter(|relation| relation.kind == kind);
        found.next().map(|relation| relation.target.clone())
    }
}

/// Where a target is, seen from the root. It is written from the folder of the part that names it,
/// unless it begins with a slash.
fn path(folder: &str, target: &str) -> String {
    let folder = if target.starts_with('/') { "" } else { folder };
    let mut path: Vec<&str> = Vec::new();
    for step in folder.split('/').chain(target.split('/')) {
        match step {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            step => path.push(step),
        }
    }
    path.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_found_from_the_folder_of_its_part() {
        for (folder, target, expected) in [
            ("xl", "worksheets/sheet1.xml", "xl/worksheets/sheet1.xml"),
            ("xl", "/xl/worksheets/a b.xml", "xl/worksheets/a b.xml"),
            ("xl", "../xl/./styles.xml", "xl/styles.xml"),
            ("", "xl/workbook.xml", "xl/workbook.xml"),
            ("", "../../workbook.xml", "workbook.xml"),
        ] {
            assert_eq!(path(folder, target), expected, "{folder} and {target}");
        }
    }
}
