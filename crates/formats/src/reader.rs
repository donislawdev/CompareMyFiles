//! The second look at a file: from bytes to letters, and from letters to a table.

use compare_core::{Lines, Note, ReadProblem};
use encoding_rs::{Decoder, DecoderResult};

use crate::csv::CsvReader;
use crate::{File, Form, Layout, TextPlan};

/// Letters are decoded in portions that stay in the fast memory of the processor.
const PORTION: usize = 64 << 10;

pub struct Reader {
    decoder: Decoder,
    portion: String,
    csv: CsvReader,
    plan: TextPlan,
    unreadable: Lines,
}

impl Reader {
    #[must_use]
    pub fn new(plan: TextPlan) -> Self {
        Self {
            decoder: plan.form.encoding.0.new_decoder_with_bom_removal(),
            portion: String::with_capacity(PORTION),
            csv: CsvReader::new(plan.form.separator, plan.skipped),
            plan,
            unreadable: Lines::default(),
        }
    }

    /// Reads the next piece of the file, cut anywhere.
    ///
    /// # Errors
    /// `TooLarge` when the table outgrows its limits.
    pub fn take(&mut self, piece: &[u8]) -> Result<(), ReadProblem> {
        self.decode(piece, false)
    }

    /// # Errors
    /// The reason why there is no table.
    pub fn finish(mut self) -> Result<File, ReadProblem> {
        self.decode(&[], true)?;
        let (table, notes) = self.csv.finish(self.plan.rules)?;
        let unreadable =
            (!self.unreadable.is_empty()).then_some(Note::UnreadableCharacters(self.unreadable));
        let layout = Layout {
            header: self.plan.rules.header,
            form: Form::Text(self.plan.form),
        };
        Ok(File {
            table,
            notes: unreadable.into_iter().chain(notes).collect(),
            layout,
        })
    }

    fn decode(&mut self, piece: &[u8], last: bool) -> Result<(), ReadProblem> {
        let mut rest = piece;
        loop {
            let (result, read) =
                self.decoder
                    .decode_to_string_without_replacement(rest, &mut self.portion, last);
            rest = &rest[read..];
            let unreadable = matches!(result, DecoderResult::Malformed(..));
            if unreadable {
                self.portion.push(char::REPLACEMENT_CHARACTER);
            }
            self.csv.take(&self.portion)?;
            self.portion.clear();
            if unreadable {
                self.unreadable.add(self.csv.line());
            }
            if matches!(result, DecoderResult::InputEmpty) {
                return Ok(());
            }
        }
    }
}
