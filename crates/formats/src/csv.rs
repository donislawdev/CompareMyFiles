//! Values split by commas, as Excel and most programs write them.
//!
//! A reader of our own, because no row may disappear without a word and a quotation mark
//! that is never closed has to be named with its line. The `csv` crate drops empty rows and
//! reads such a mark to the end of the file, both silently. In the tests it is the second
//! opinion about everything else.

use compare_core::{CellsBuilder, Note, ReadProblem, Step, Table};
use memchr::{memchr, memchr2_iter, memchr3};

const SEPARATOR: u8 = b',';
const QUOTE: u8 = b'"';
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

pub struct CsvReader {
    cells: CellsBuilder,
    at: usize,
    line: u32,
    /// The number of cells in the header.
    width: Option<usize>,
    shorter: u64,
    longer: u64,
    first_uneven: Option<u32>,
}

impl CsvReader {
    pub fn new(bytes: &[u8]) -> Self {
        Self {
            cells: CellsBuilder::default(),
            at: if bytes.starts_with(BYTE_ORDER_MARK) {
                BYTE_ORDER_MARK.len()
            } else {
                0
            },
            line: 1,
            width: None,
            shorter: 0,
            longer: 0,
            first_uneven: None,
        }
    }

    pub fn step(&mut self, bytes: &[u8], amount: usize) -> Result<Step, ReadProblem> {
        let stop = self.at.saturating_add(amount.max(1));
        while self.at < bytes.len() {
            if self.at >= stop {
                return Ok(Step::More);
            }
            self.row(bytes)?;
        }
        Ok(Step::Done)
    }

    pub fn finish(self) -> Result<(Table, Vec<Note>), ReadProblem> {
        let (shorter, longer) = (self.shorter, self.longer);
        let uneven = self.first_uneven.map(|first| Note::UnevenRows {
            shorter,
            longer,
            first,
        });
        let (table, notes) = Table::new(self.cells.finish()?)?;
        let count = table.empty_rows();
        let empty = (count > 0).then_some(Note::EmptyRows { count });
        Ok((
            table,
            empty.into_iter().chain(uneven).chain(notes).collect(),
        ))
    }

    fn row(&mut self, bytes: &[u8]) -> Result<(), ReadProblem> {
        let line = self.line;
        let mut cells = 0;
        loop {
            if bytes.get(self.at) == Some(&QUOTE) {
                self.quoted(bytes)?;
            }
            // After a closed quotation there is normally nothing left. When there is, it
            // belongs to the value, as in Excel.
            let rest = &bytes[self.at..];
            let end = memchr3(SEPARATOR, b'\n', b'\r', rest).unwrap_or(rest.len());
            self.cells.text(&rest[..end])?;
            self.cells.end_cell();
            cells += 1;
            self.at += end;
            match &rest[end..] {
                [SEPARATOR, ..] => self.at += 1,
                [b'\r', b'\n', ..] => break self.at += 2,
                [_, ..] => break self.at += 1,
                [] => break,
            }
        }
        self.line = self.line.saturating_add(1);
        let used = self.cells.end_row(line);
        if used > 0 {
            self.check_width(line, cells, used);
        }
        Ok(())
    }

    /// Reads from an opening quotation mark to the closing one. Two marks inside are one.
    fn quoted(&mut self, bytes: &[u8]) -> Result<(), ReadProblem> {
        let opened = self.line;
        loop {
            self.at += 1;
            let rest = &bytes[self.at..];
            let length = memchr(QUOTE, rest).ok_or(ReadProblem::UnclosedQuote { line: opened })?;
            let piece = &rest[..length];
            self.cells.text(piece)?;
            self.line = self.line.saturating_add(line_ends(piece));
            self.at += length + 1;
            if bytes.get(self.at) != Some(&QUOTE) {
                return Ok(());
            }
            self.cells.text(&[QUOTE])?;
        }
    }

    /// Empty cells after the last column of the header hold nothing, so they do not count.
    fn check_width(&mut self, line: u32, cells: usize, used: usize) {
        let width = *self.width.get_or_insert(cells);
        let (shorter, longer) = (cells < width, used > width);
        self.shorter += u64::from(shorter);
        self.longer += u64::from(longer);
        if shorter || longer {
            self.first_uneven.get_or_insert(line);
        }
    }
}

/// Windows ends a line with two characters, Linux and macOS with the second of them and
/// very old Macs with the first.
fn line_ends(text: &[u8]) -> u32 {
    let ends = memchr2_iter(b'\n', b'\r', text)
        .filter(|&i| text[i] == b'\n' || text.get(i + 1) != Some(&b'\n'))
        .count();
    u32::try_from(ends).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn read(text: &[u8], amount: usize) -> Result<(Table, Vec<Note>), ReadProblem> {
        let mut reader = CsvReader::new(text);
        while reader.step(text, amount)? == Step::More {}
        reader.finish()
    }

    /// The header and the rows, each with the line it starts in.
    fn rows(table: &Table) -> Vec<(u32, Vec<String>)> {
        let columns = 0..table.names().len();
        let row = |r| {
            (
                table.line(r),
                columns
                    .clone()
                    .map(|c| table.cell(c, r).to_owned())
                    .collect(),
            )
        };
        (0..table.rows()).map(row).collect()
    }

    fn row(line: u32, cells: &[&str]) -> (u32, Vec<String>) {
        (line, cells.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn quotation_marks_line_ends_and_the_mark_at_the_start() {
        let text = b"\xEF\xBB\xBFId,Note\r\n1,\"a, \"\"b\"\"\r\nc\"\n\n2,\"x\"y\r3,5\" pipe";
        let (table, notes) = read(text, 1).expect("correct");
        assert_eq!(table.names(), ["Id", "Note"]);
        assert_eq!(
            rows(&table),
            [
                row(2, &["1", "a, \"b\"\r\nc"]),
                row(5, &["2", "xy"]),
                row(6, &["3", "5\" pipe"])
            ]
        );
        assert_eq!(notes, [Note::EmptyRows { count: 1 }]);
    }

    #[test]
    fn rows_of_another_width_are_read_and_counted() {
        let (table, notes) = read(b"a,b\n1\n1,2,,\n1,2,3\n,,\n", 99).expect("correct");
        assert_eq!(rows(&table)[0], row(2, &["1", "", ""]));
        assert_eq!(
            notes,
            [
                Note::EmptyRows { count: 1 },
                Note::UnevenRows {
                    shorter: 1,
                    longer: 1,
                    first: 2
                },
                Note::NamelessColumns {
                    count: 1,
                    first: "C".into()
                },
            ]
        );
    }

    #[test]
    fn a_quotation_mark_never_closed_is_named_with_its_line() {
        let problem = read(b"a,b\n1,\"two\nlines\"\n2,\"open\n3,4\n", 99).err();
        assert_eq!(problem, Some(ReadProblem::UnclosedQuote { line: 4 }));
    }

    #[test]
    fn a_file_without_a_value_is_empty() {
        for text in [&b""[..], b"\n\r\n", b",,\n\"\"\n", b"\xEF\xBB\xBF"] {
            assert_eq!(read(text, 99).err(), Some(ReadProblem::Empty), "{text:?}");
        }
    }

    /// What the `csv` crate reads, without the rows that have no value.
    fn second_opinion(text: &[u8]) -> Vec<Vec<String>> {
        let mut reader = ::csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(text);
        reader
            .records()
            .map(|r| {
                r.expect("text")
                    .iter()
                    .map(ToOwned::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|r| r.iter().any(|cell| !cell.is_empty()))
            .collect()
    }

    fn without_empty_end(mut cells: Vec<String>) -> Vec<String> {
        while cells.last().is_some_and(String::is_empty) {
            cells.pop();
        }
        cells
    }

    proptest! {
        #[test]
        fn another_reader_sees_the_same_values(text in "[ab,\"\n\r\u{105}]{0,60}", amount in 1..70usize) {
            // Without the first row, whose values became names of columns.
            let expected = second_opinion(text.as_bytes()).into_iter().skip(1).map(without_empty_end);
            match read(text.as_bytes(), amount) {
                Ok((table, _)) => {
                    let ours = rows(&table).into_iter().map(|(_, cells)| without_empty_end(cells));
                    prop_assert_eq!(ours.collect::<Vec<_>>(), expected.collect::<Vec<_>>());
                }
                Err(ReadProblem::Empty) => prop_assert_eq!(expected.count(), 0),
                Err(problem) => prop_assert!(
                    matches!(problem, ReadProblem::UnclosedQuote { .. }) && text.contains('"'),
                    "{problem:?}"
                ),
            }
        }

        #[test]
        fn any_bytes_are_answered(bytes in proptest::collection::vec(any::<u8>(), 0..200), amount in 1..99usize) {
            let whole = read(&bytes, usize::MAX).map(|(table, notes)| (rows(&table), notes));
            let pieces = read(&bytes, amount).map(|(table, notes)| (rows(&table), notes));
            prop_assert_eq!(whole, pieces);
        }
    }
}
