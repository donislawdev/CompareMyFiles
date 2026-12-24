//! The second look at a file: from bytes to letters, and from letters to a table.

use compare_core::{Lines, Note, ReadProblem, Table};
use encoding_rs::{Decoder, DecoderResult};

use crate::csv::CsvReader;
use crate::{FirstLine, Layout};

/// Letters are decoded in portions that stay in the fast memory of the processor.
const PORTION: usize = 64 << 10;

pub struct Reader {
    decoder: Decoder,
    portion: String,
    csv: CsvReader,
    is_list: bool,
    unreadable: Lines,
}

impl Reader {
    #[must_use]
    pub fn new(layout: Layout) -> Self {
        Self {
            decoder: layout.encoding.0.new_decoder_with_bom_removal(),
            portion: String::with_capacity(PORTION),
            csv: CsvReader::new(layout.separator, layout.first_line == FirstLine::Setting),
            is_list: layout.first_line == FirstLine::Item,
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
    pub fn finish(mut self) -> Result<(Table, Vec<Note>), ReadProblem> {
        self.decode(&[], true)?;
        let (table, notes) = self.csv.finish(self.is_list)?;
        let unreadable =
            (!self.unreadable.is_empty()).then_some(Note::UnreadableCharacters(self.unreadable));
        Ok((table, unreadable.into_iter().chain(notes).collect()))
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
