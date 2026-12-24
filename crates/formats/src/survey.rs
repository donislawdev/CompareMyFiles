//! The first look at a file: what it is, how its letters are saved and what separates its values.

use compare_core::{Kind, ReadProblem, Step};
use memchr::memmem;

use crate::encoding::{Encoding, Letters};
use crate::table::Rules;
use crate::{Header, InputSpec, TextForm, separator, title};

/// The start of the file, from which the separator is found.
const SAMPLE: usize = 256 << 10;

const PACKED: &[u8] = b"PK\x03\x04";
/// Old files of office programs, and new ones with a password.
const OLD: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";
const PDF: &[u8] = b"%PDF-";
const MARKUP: [&str; 4] = ["<html", "<!doctype", "<table", "<?xml"];
/// The name of the part with the content of a file with a password: `EncryptedPackage` in UTF-16.
const LOCKED: &[u8] = b"E\0n\0c\0r\0y\0p\0t\0e\0d\0P\0a\0c\0k\0a\0g\0e\0";

/// What a file is, after the first look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Text(TextPlan),
    /// A packed file. It has to be opened to see whether it is a workbook.
    Packed,
}

/// How to read a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextPlan {
    pub(crate) form: TextForm,
    pub(crate) rules: Rules,
    /// Lines at the start that are not data: those above the header, and `sep=;`, which tells
    /// Excel the separator.
    pub(crate) skipped: u32,
}

pub struct Survey {
    spec: InputSpec,
    sample: Vec<u8>,
    /// The end of the last piece of an old file, because a name can be cut between two pieces.
    tail: Vec<u8>,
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
            tail: Vec::new(),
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
        if self.sample.starts_with(PDF) {
            return Err(ReadProblem::Unsupported(Kind::Pdf));
        }
        if self.sample.starts_with(PACKED) {
            return Ok(Step::Done);
        }
        if self.sample.starts_with(OLD) {
            return self.look_for_lock(piece);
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

    fn look_for_lock(&mut self, piece: &[u8]) -> Result<Step, ReadProblem> {
        self.tail.extend_from_slice(piece);
        if memmem::find(&self.tail, LOCKED).is_some() {
            return Err(ReadProblem::Locked);
        }
        let old = self.tail.len().saturating_sub(LOCKED.len());
        self.tail.drain(..old);
        Ok(Step::More)
    }

    /// # Errors
    /// `Unsupported` when the content is neither a text nor a packed file, and `UnclearSeparator`.
    pub fn finish(self) -> Result<What, ReadProblem> {
        if self.sample.starts_with(PACKED) {
            return Ok(What::Packed);
        }
        if self.sample.starts_with(OLD) {
            return Err(ReadProblem::Unsupported(Kind::OldExcel));
        }
        self.text().map(What::Text)
    }

    fn text(self) -> Result<TextPlan, ReadProblem> {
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
        let mut plan = TextPlan {
            form: TextForm {
                encoding,
                guessed,
                separator: None,
            },
            rules: Rules {
                header,
                is_list: self.spec.is_list,
                table_below: None,
            },
            skipped: 0,
        };
        if self.spec.is_list {
            return Ok(plan);
        }
        // The last row of the sample may be cut, and then it says nothing.
        let end = text.rfind(['\n', '\r']).filter(|_| self.goes_on);
        let whole_rows = end.map_or(&*text, |end| &text[..end]);
        let setting = separator::setting(whole_rows);
        let above = match header {
            Header::In(line) => line.saturating_sub(1),
            Header::First | Header::Absent => 0,
        };
        plan.skipped = above.max(u32::from(setting.is_some()));
        plan.form.separator = self.spec.separator.or(setting);
        if plan.form.separator.is_none() {
            plan.form.separator = separator::recognise(whole_rows, plan.skipped)?;
            // Somebody who gave the separator sees the title as a row of the table.
            if header == Header::First {
                plan.rules.table_below = title::table_below(whole_rows);
            }
        }
        Ok(plan)
    }
}
