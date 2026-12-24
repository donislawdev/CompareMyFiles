//! The formats of numbers. A sheet writes a date as the number of its day, and only the format of the
//! cell says that it is one.

use std::collections::HashMap;

use quick_xml::events::Event;

use crate::fault::Fault;
use crate::xml::{Xml, attribute};

/// What a number means with the format of its cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Number,
    /// With a day, a month or a year.
    Day,
    /// Only with hours, minutes or seconds.
    Time,
    /// Hours that go on after 24.
    Elapsed,
}

/// The formats of the cells, by the number that a cell gives.
#[derive(Debug, Default)]
pub struct Styles(Vec<Format>);

impl Styles {
    /// Nothing when the workbook does not have so many.
    pub fn format(&self, style: usize) -> Option<Format> {
        self.0.get(style).copied()
    }

    pub fn read(xml: &mut Xml) -> Result<Self, Fault> {
        let mut custom: HashMap<String, Format> = HashMap::new();
        let mut formats = Vec::new();
        let mut are_cells = false;
        loop {
            let event = xml.next()?;
            let element = match &event {
                Event::Start(element) | Event::Empty(element) => element,
                Event::End(element) if element.local_name().as_ref() == "cellXfs" => {
                    are_cells = false;
                    continue;
                }
                Event::Eof => return Ok(Self(formats)),
                _ => continue,
            };
            match element.local_name().as_ref() {
                "numFmt" => {
                    let id = attribute(element, "numFmtId")?.unwrap_or_default();
                    let code = attribute(element, "formatCode")?.unwrap_or_default();
                    custom.insert(id.trim().to_owned(), of_code(&code));
                }
                "cellXfs" => are_cells = true,
                "xf" if are_cells => {
                    let id = attribute(element, "numFmtId")?.unwrap_or_default();
                    let known = custom.get(id.trim()).copied();
                    formats.push(known.unwrap_or_else(|| built_in(id.trim())));
                }
                _ => {}
            }
        }
    }
}

/// Formats that are not written in the file, by their numbers in ISO/IEC 29500-1, 18.8.30. Some
/// numbers mean a day in one language and a time in another one.
fn built_in(id: &str) -> Format {
    match id.parse().unwrap_or(0) {
        14..=17 | 22 | 27..=31 | 34..=36 | 50..=58 | 71..=74 | 77 | 81 => Format::Day,
        18..=21 | 32 | 33 | 45 | 47 | 75 | 76 | 78 | 80 => Format::Time,
        46 | 79 => Format::Elapsed,
        _ => Format::Number,
    }
}

/// What a code such as `yyyy-mm-dd` or `0.00 "days"` makes of a number. Only the part for numbers
/// above zero counts, which is the first one.
fn of_code(code: &str) -> Format {
    let (mut has_day, mut has_month, mut has_time) = (false, false, false);
    let mut letters = code.chars();
    while let Some(letter) = letters.next() {
        match letter.to_ascii_lowercase() {
            // What stands between quotation marks or after these signs is only shown.
            '"' => {
                letters.by_ref().find(|&letter| letter == '"');
            }
            '\\' | '_' | '*' => {
                letters.next();
            }
            '[' => {
                let inside: String = letters.by_ref().take_while(|&l| l != ']').collect();
                let is_time = |letter: char| matches!(letter.to_ascii_lowercase(), 'h' | 'm' | 's');
                if !inside.is_empty() && inside.chars().all(is_time) {
                    return Format::Elapsed;
                }
            }
            ';' => break,
            'y' | 'd' => has_day = true,
            // Minutes when they stand next to hours or seconds.
            'm' => has_month = true,
            'h' | 's' => has_time = true,
            // A place for a digit. In a date it stands only after the seconds.
            '0' | '#' | '?' if !has_time => return Format::Number,
            _ => {}
        }
    }
    match (has_day, has_time) {
        (true, _) => Format::Day,
        (false, true) => Format::Time,
        (false, false) if has_month => Format::Day,
        (false, false) => Format::Number,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_shows_whether_a_number_is_a_date() {
        for (code, expected) in [
            ("General", Format::Number),
            ("0", Format::Number),
            ("0.00", Format::Number),
            ("#,##0.00 \"days\"", Format::Number),
            ("0 \"szt.\"", Format::Number),
            ("[Red]0.00", Format::Number),
            ("0.00E+00", Format::Number),
            ("#,##0\\ [$USD]", Format::Number),
            ("_-* #,##0.00\\ _z_d_-", Format::Number),
            ("@", Format::Number),
            ("", Format::Number),
            ("General;yyyy", Format::Number),
            ("yyyy\\-mm\\-dd", Format::Day),
            ("[$-415]d mmmm yyyy", Format::Day),
            ("dd/mm/yyyy hh:mm", Format::Day),
            ("yyyy\"-\"mm", Format::Day),
            ("mmm", Format::Day),
            ("[$-411]ge.m.d", Format::Day),
            ("DD.MM.YYYY", Format::Day),
            ("h:mm", Format::Time),
            ("mm:ss.0", Format::Time),
            ("[$-F400]h:mm:ss\\ AM/PM", Format::Time),
            ("[h]:mm", Format::Elapsed),
            ("[Red][hh]:mm:ss", Format::Elapsed),
            ("[mm]:ss", Format::Elapsed),
            // Broken codes end where the text ends.
            ("\"yyyy", Format::Number),
            ("[h", Format::Elapsed),
            ("0\\", Format::Number),
        ] {
            assert_eq!(of_code(code), expected, "{code}");
        }
    }

    #[test]
    fn a_format_can_be_known_by_its_number() {
        for (id, expected) in [
            ("14", Format::Day),
            ("20", Format::Time),
            ("46", Format::Elapsed),
            ("0", Format::Number),
            ("10", Format::Number),
            ("49", Format::Number),
            ("164", Format::Number),
            ("x", Format::Number),
        ] {
            assert_eq!(built_in(id), expected, "{id}");
        }
    }
}
