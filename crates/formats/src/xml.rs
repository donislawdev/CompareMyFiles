//! The XML inside a packed file, one element after another.

use std::borrow::Cow;
use std::io::ErrorKind;

use compare_core::ReadProblem;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Error, Reader, XmlVersion};

use crate::fault::Fault;
use crate::package::Part;

/// No spreadsheet has more elements inside each other. A hostile file can have millions.
const DEEPEST: usize = 200;
/// The longest text of one element. Excel stops at 32 767 letters.
const LONGEST: usize = 64 << 20;

pub struct Xml {
    reader: Reader<Part>,
    buffer: Vec<u8>,
    depth: usize,
}

impl Xml {
    pub fn new(part: Part) -> Self {
        Self {
            reader: Reader::from_reader(part),
            buffer: Vec::new(),
            depth: 0,
        }
    }

    /// The next piece of the part. After `Eof` every byte of it was read and checked, so a reader
    /// that stops earlier knows less than it should.
    pub fn next(&mut self) -> Result<Event<'_>, Fault> {
        self.buffer.clear();
        self.reader.get_mut().allow(LONGEST);
        let event = self.reader.read_event_into(&mut self.buffer);
        let event = event.map_err(|error| fault(&error))?;
        match &event {
            Event::Start(_) => self.depth += 1,
            Event::End(_) => self.depth = self.depth.saturating_sub(1),
            // An element that was never closed: the end of the part is missing.
            Event::Eof if self.depth > 0 => return Err(Fault::Damaged),
            _ => {}
        }
        if self.depth > DEEPEST {
            return Err(Fault::Damaged);
        }
        Ok(event)
    }
}

fn fault(error: &Error) -> Fault {
    match error {
        Error::Io(error) if error.kind() == ErrorKind::FileTooLarge => {
            Fault::Whole(ReadProblem::TooLarge)
        }
        _ => Fault::Damaged,
    }
}

/// Adds the text of an event to `text`. A value can come in many of them: as letters, as `&amp;`, in
/// CDATA and around a comment.
pub fn add_text(event: &Event, text: &mut String) -> Result<(), Fault> {
    match event {
        Event::Text(piece) => text.push_str(&piece.xml10_content()),
        Event::CData(piece) => text.push_str(&piece.xml10_content()),
        Event::GeneralRef(name) => {
            let letter = name.resolve_char_ref().map_err(|_| Fault::Damaged)?;
            match letter {
                Some(letter) => text.push(letter),
                None => text.push_str(resolve_predefined_entity(name).ok_or(Fault::Damaged)?),
            }
        }
        _ => {}
    }
    Ok(())
}

/// The name of an attribute without its prefix, and the value.
type Attribute<'a> = (&'a str, Cow<'a, str>);

pub fn attributes<'a>(
    element: &'a BytesStart,
) -> impl Iterator<Item = Result<Attribute<'a>, Fault>> {
    let mut all = element.attributes();
    all.with_checks(false);
    all.map(|attribute| {
        let attribute = attribute.map_err(|_| Fault::Damaged)?;
        let value = attribute.normalized_value(XmlVersion::Implicit1_0);
        let name = attribute.key.local_name().into_inner();
        Ok((name, value.map_err(|_| Fault::Damaged)?))
    })
}

pub fn attribute<'a>(element: &'a BytesStart, name: &str) -> Result<Option<Cow<'a, str>>, Fault> {
    for attribute in attributes(element) {
        let (found, value) = attribute?;
        if found == name {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

/// Whether an attribute says yes.
pub fn is_on(value: &str) -> bool {
    matches!(value.trim(), "1" | "true" | "on")
}
