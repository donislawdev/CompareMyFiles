//! What stands in one cell, from the letters of the file to the text that is compared.

use compare_core::CellKind;
use quick_xml::events::BytesStart;

use super::moment::{add_iso, add_moment};
use super::number::{Written, add_number};
use super::rows::Address;
use super::styles::{Format, Styles};
use super::texts::{Texts, unescape};
use crate::fault::Fault;
use crate::xml::attributes;

/// What a sheet shares with the others of its workbook.
#[derive(Default)]
pub struct Shared {
    pub texts: Texts,
    pub styles: Styles,
    pub is_1904: bool,
}

/// A cell as it stands in the file.
#[derive(Default)]
pub struct Stored {
    form: Form,
    /// Nothing when the cell does not say it.
    style: Option<usize>,
    /// The letters of the value.
    pub text: String,
    pub has_value: bool,
    pub formula: String,
    pub has_formula: bool,
    /// The first of the cells that use this formula.
    pub formula_of: Option<Address>,
}

/// How a cell stores its value.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Form {
    #[default]
    Number,
    /// The number of a text.
    Shared,
    /// The text itself.
    Inline,
    /// The text that a formula gave.
    Result,
    Logical,
    Error,
    Date,
    Unknown,
}

/// What a person should know about a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Odd {
    NoResult,
    Unreadable,
    UnknownFormat,
}

impl Stored {
    /// Begins the next cell. Returns where it is, when it says so.
    pub fn open(&mut self, element: &BytesStart) -> Result<Option<Address>, Fault> {
        self.clear();
        let mut address = None;
        for attribute in attributes(element) {
            let (name, value) = attribute?;
            match name {
                "r" => address = Some(Address::read(value.trim()).ok_or(Fault::Damaged)?),
                "s" => self.style = Some(value.trim().parse().unwrap_or(usize::MAX)),
                "t" => self.form = Form::said(&value),
                _ => {}
            }
        }
        Ok(address)
    }

    /// Keeps the room for the letters, so that the next cell does not ask for it again.
    fn clear(&mut self) {
        self.text.clear();
        self.formula.clear();
        *self = Self {
            text: std::mem::take(&mut self.text),
            formula: std::mem::take(&mut self.formula),
            ..Self::default()
        };
    }

    /// Writes the text that is compared to `value`.
    pub fn read(&mut self, shared: &Shared, value: &mut String) -> (CellKind, Option<Odd>) {
        value.clear();
        let is_empty_text = self.form == Form::Result && self.has_value;
        if self.text.is_empty() && !is_empty_text {
            if self.has_formula {
                self.add_formula(value);
                return (CellKind::Formula, Some(Odd::NoResult));
            }
            return (CellKind::Written, None);
        }
        let mut odd = None;
        let kind = match self.form {
            Form::Number => {
                let format = self.format(&shared.styles);
                odd = format.is_none().then_some(Odd::UnknownFormat);
                let format = format.unwrap_or(Format::Number);
                add_formatted(self.text.trim(), format, shared.is_1904, value)
            }
            Form::Shared => {
                let number = self.text.trim().parse().ok();
                let text = number.and_then(|number| shared.texts.get(number));
                value.push_str(text.unwrap_or_default());
                text.map(|_| CellKind::Text)
            }
            Form::Inline | Form::Result => {
                unescape(&mut self.text);
                value.push_str(&self.text);
                Some(CellKind::Text)
            }
            Form::Logical => {
                let word = logical(&self.text);
                value.push_str(word.unwrap_or_default());
                word.map(|_| CellKind::Logical)
            }
            Form::Error => {
                value.push_str(self.text.trim());
                Some(CellKind::Error)
            }
            Form::Date => {
                add_iso(self.text.trim(), value);
                Some(CellKind::Date)
            }
            Form::Unknown => None,
        };
        if let Some(kind) = kind {
            return (kind, odd);
        }
        value.clear();
        value.push(char::REPLACEMENT_CHARACTER);
        (CellKind::Error, Some(Odd::Unreadable))
    }

    /// Nothing for a format that the workbook does not have.
    fn format(&self, styles: &Styles) -> Option<Format> {
        let style = self.style.unwrap_or_default();
        // A workbook without styles has no formats at all, and nobody misses the first one.
        let plain = (style == 0).then_some(Format::Number);
        styles.format(style).or(plain)
    }

    /// The formula as Excel shows it. `=[B2]` is the one of the cell B2, moved to this place.
    fn add_formula(&self, value: &mut String) {
        value.push('=');
        match self.formula_of {
            Some(first) if self.formula.is_empty() => {
                value.push('[');
                value.push_str(&first.name());
                value.push(']');
            }
            _ => value.push_str(&self.formula),
        }
    }
}

impl Form {
    fn said(kind: &str) -> Self {
        match kind {
            "n" => Self::Number,
            "s" => Self::Shared,
            "inlineStr" => Self::Inline,
            "str" => Self::Result,
            "b" => Self::Logical,
            "e" => Self::Error,
            "d" => Self::Date,
            _ => Self::Unknown,
        }
    }
}

/// Adds a number, or the date that it is with this format. Nothing when it is no number.
fn add_formatted(
    written: &str,
    format: Format,
    is_1904: bool,
    value: &mut String,
) -> Option<CellKind> {
    if format != Format::Number
        && let Some(number) = Written::read(written)
        && add_moment(&number, format, is_1904, value)
    {
        return Some(CellKind::Date);
    }
    add_number(written, value).then_some(CellKind::Number)
}

/// As Excel shows it in English. Every language of Excel has its own words.
fn logical(text: &str) -> Option<&'static str> {
    match text.trim() {
        "1" | "true" => Some("TRUE"),
        "0" | "false" => Some("FALSE"),
        _ => None,
    }
}
