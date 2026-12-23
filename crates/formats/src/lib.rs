//! Turning the bytes of a file into a table and notes about what was unusual in it.
//!
//! A reader never decides what counts as a difference. It says what it saw.

mod csv;

use compare_core::{Kind, Note, ReadProblem, Step, Table};

use crate::csv::CsvReader;

/// Reads one file. What the file is, its content decides and not its name.
pub struct Reader(CsvReader);

impl Reader {
    /// # Errors
    /// `Unsupported` when the content is not a text.
    pub fn new(bytes: &[u8]) -> Result<Self, ReadProblem> {
        const SIGNATURES: [(&[u8], Kind); 3] = [
            (b"PK\x03\x04", Kind::Packed),
            (b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", Kind::OldExcel),
            (b"%PDF-", Kind::Pdf),
        ];
        match SIGNATURES
            .iter()
            .find(|(start, _)| bytes.starts_with(start))
        {
            Some((_, kind)) => Err(ReadProblem::Unsupported(*kind)),
            None => Ok(Self(CsvReader::new(bytes))),
        }
    }

    /// Reads about `amount` more bytes. A row is never cut in half, however long it is.
    ///
    /// # Errors
    /// The reason why the file cannot be read.
    pub fn step(&mut self, bytes: &[u8], amount: usize) -> Result<Step, ReadProblem> {
        self.0.step(bytes, amount)
    }

    /// # Errors
    /// The reason why the file cannot be read.
    pub fn finish(self) -> Result<(Table, Vec<Note>), ReadProblem> {
        self.0.finish()
    }
}
