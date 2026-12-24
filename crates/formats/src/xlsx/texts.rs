//! The texts of a workbook. A sheet has only their numbers, because most of them repeat.

use compare_core::{ReadProblem, Step};
use quick_xml::events::Event;

use crate::fault::Fault;
use crate::xml::{Xml, add_text};

/// More text than this is a hostile file, or a workbook that no program can open.
const LARGEST: usize = 1 << 30;

#[derive(Debug, Default)]
pub struct Texts {
    all: String,
    /// Where each of them ends.
    ends: Vec<u32>,
}

impl Texts {
    pub fn get(&self, number: usize) -> Option<&str> {
        let end = *self.ends.get(number)?;
        let start = number.checked_sub(1).map_or(0, |before| self.ends[before]);
        Some(&self.all[start as usize..end as usize])
    }

    fn add(&mut self, text: &str) -> Result<(), Fault> {
        self.all.push_str(text);
        let end = u32::try_from(self.all.len()).ok();
        let end = end.filter(|_| self.all.len() <= LARGEST);
        self.ends.push(end.ok_or(ReadProblem::TooLarge)?);
        Ok(())
    }
}

/// Reads the texts step by step.
pub struct TextsReader {
    xml: Xml,
    texts: Texts,
    text: String,
    letters: TextLetters,
}

/// Which letters inside of a text belong to it.
#[derive(Default)]
pub struct TextLetters {
    is_inside: bool,
    /// How a Japanese text is read aloud. Excel shows it above the text.
    reading_aloud: usize,
}

impl TextLetters {
    /// Follows the elements, and adds the letters of an event when they belong to the text.
    pub fn take(&mut self, event: &Event, text: &mut String) -> Result<(), Fault> {
        match event {
            Event::Start(element) => match element.local_name().as_ref() {
                "t" => self.is_inside = self.reading_aloud == 0,
                "rPh" => self.reading_aloud += 1,
                _ => {}
            },
            Event::End(element) => match element.local_name().as_ref() {
                "t" => self.is_inside = false,
                "rPh" => self.reading_aloud = self.reading_aloud.saturating_sub(1),
                _ => {}
            },
            event if self.is_inside => add_text(event, text)?,
            _ => {}
        }
        Ok(())
    }
}

impl TextsReader {
    pub fn new(xml: Xml) -> Self {
        Self {
            xml,
            texts: Texts::default(),
            text: String::new(),
            letters: TextLetters::default(),
        }
    }

    /// Takes about this many elements.
    pub fn step(&mut self, elements: usize) -> Result<Step, Fault> {
        for _ in 0..elements {
            let event = self.xml.next()?;
            match &event {
                Event::Empty(element) if element.local_name().as_ref() == "si" => {
                    self.texts.add("")?;
                }
                Event::End(element) if element.local_name().as_ref() == "si" => {
                    unescape(&mut self.text);
                    self.texts.add(&self.text)?;
                    self.text.clear();
                }
                Event::Eof => return Ok(Step::Done),
                event => self.letters.take(event, &mut self.text)?,
            }
        }
        Ok(Step::More)
    }

    pub fn finish(&mut self) -> Texts {
        std::mem::take(&mut self.texts)
    }
}

/// XML cannot hold every character, so Excel writes some of them as `_x000D_`, and the same letters
/// typed by a person as `_x005F_x000D_`.
pub fn unescape(text: &mut String) {
    let Some(start) = text.find("_x") else {
        return;
    };
    let escaped = text.split_off(start);
    let mut rest = &escaped[..];
    while let Some(at) = rest.find("_x") {
        text.push_str(&rest[..at]);
        let digits = rest.get(at + 2..at + 6);
        let digits = digits.filter(|_| rest[at + 6..].starts_with('_'));
        let is_hex = |digits: &&str| digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        let code = digits
            .filter(is_hex)
            .and_then(|d| u32::from_str_radix(d, 16).ok());
        let length = match code.and_then(char::from_u32) {
            Some(letter) => {
                text.push(letter);
                7
            }
            None => {
                text.push_str("_x");
                2
            }
        };
        rest = &rest[at + length..];
    }
    text.push_str(rest);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_that_xml_cannot_hold_come_back() {
        for (written, expected) in [
            ("plain", "plain"),
            ("a_x000D_b", "a\rb"),
            ("_x005F_x000D_", "_x000D_"),
            ("_x000d__x0009_", "\r\t"),
            // An emoji takes two codes, and half of one is no character.
            ("_xD83D_", "_xD83D_"),
            ("_x+00D_ _x00D_ _x", "_x+00D_ _x00D_ _x"),
            ("a_x000", "a_x000"),
            ("_x00\u{17c}_", "_x00\u{17c}_"),
            ("_x00\u{17c}\u{17c}\u{17c}", "_x00\u{17c}\u{17c}\u{17c}"),
        ] {
            let mut text = written.to_owned();
            unescape(&mut text);
            assert_eq!(text, expected, "{written}");
        }
    }
}
