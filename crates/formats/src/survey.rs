//! The first look at a file: what it is, how its letters are saved and what separates its values.

use compare_core::{Kind, ReadProblem, Step};

use crate::encoding::{Encoding, Letters};
use crate::{Header, InputSpec, Layout, separator, title};

/// The start of the file, from which the separator is found.
const SAMPLE: usize = 256 << 10;

/// How a file starts that is certainly not a table in a text.
const SIGNATURES: [(&[u8], Kind); 3] = [
    (b"PK\x03\x04", Kind::Packed),
    (b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", Kind::OldExcel),
    (b"%PDF-", Kind::Pdf),
];
const MARKUP: [&str; 4] = ["<html", "<!doctype", "<table", "<?xml"];

pub struct Survey {
    spec: InputSpec,
    sample: Vec<u8>,
    /// The file goes on after the sample.
    goes_on: bool,
    letters: Letters,
}

impl Survey {
    #[must_use]
    pub fn new(spec: InputSpec) -> Self {
        Self {
            spec,
            sample: Vec::new(),
            goes_on: false,
            letters: Letters::default(),
        }
    }

    /// Looks at the next piece. `Done` means that the rest would change nothing.
    ///
    /// # Errors
    /// `Unsupported` when the content is not a text.
    pub fn take(&mut self, piece: &[u8]) -> Result<Step, ReadProblem> {
        let fits = piece.len().min(SAMPLE - self.sample.len());
        self.sample.extend_from_slice(&piece[..fits]);
        self.goes_on |= fits < piece.len();
        for (start, kind) in SIGNATURES {
            if self.sample.starts_with(start) {
                return Err(ReadProblem::Unsupported(kind));
            }
        }
        let known = self.spec.encoding.is_some() || self.letters.are_settled();
        if !known {
            self.letters.take(piece);
        }
        Ok(if known && self.goes_on {
            Step::Done
        } else {
            Step::More
        })
    }

    /// # Errors
    /// `Unsupported` when the content is not a text, and `UnclearSeparator`.
    pub fn finish(self) -> Result<Layout, ReadProblem> {
        let known = Encoding::marked(&self.sample).or(self.spec.encoding);
        let (encoding, guessed) = match known {
            Some(encoding) => (encoding, false),
            None => (self.letters.encoding(&self.sample)).map_err(ReadProblem::Unsupported)?,
        };
        let text = encoding.decode(&self.sample);
        let begins = |tag: &&str| {
            let start = text.trim_start().get(..tag.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(tag))
        };
        if MARKUP.iter().any(begins) {
            return Err(ReadProblem::Unsupported(Kind::Markup));
        }
        let header = self.spec.header;
        let plain = Layout {
            encoding,
            guessed,
            separator: None,
            header,
            is_list: self.spec.is_list,
            skipped: 0,
            table_below: None,
        };
        if plain.is_list {
            return Ok(plain);
        }
        // The last row of the sample may be cut, and then it says nothing.
        let end = text.rfind(['\n', '\r']).filter(|_| self.goes_on);
        let whole_rows = end.map_or(&*text, |end| &text[..end]);
        let setting = separator::setting(whole_rows);
        let above = match header {
            Header::In(line) => line.saturating_sub(1),
            Header::First | Header::Absent => 0,
        };
        let skipped = above.max(u32::from(setting.is_some()));
        let separator = match self.spec.separator.or(setting) {
            Some(sign) => Some(sign),
            None => separator::recognise(whole_rows, skipped)?,
        };
        // Somebody who gave the separator sees the title as a row of the table.
        let may_have_title = self.spec.separator.or(setting).is_none() && header == Header::First;
        Ok(Layout {
            separator,
            skipped,
            table_below: may_have_title
                .then(|| title::table_below(whole_rows))
                .flatten(),
            ..plain
        })
    }
}
