//! Rows of values with a separator between them, as Excel and most programs write them.
//!
//! A reader of our own, because no row may disappear without a word and a quotation mark
//! that is never closed has to be named with its line. The `csv` crate drops empty rows and
//! reads such a mark to the end of the file, both silently. In the tests it is the second
//! opinion about everything else.

use compare_core::{Cells, CellsBuilder, Lines, Note, ReadProblem, Table, doubt};
use memchr::{memchr, memchr2, memchr2_iter, memchr3};

use crate::{Header, Layout};

const QUOTE: u8 = b'"';

/// Takes the text in pieces, cut anywhere between two letters.
pub struct CsvReader {
    separator: u8,
    place: Place,
    /// The last piece ended with `\r`. When the next one starts with `\n`, they are one end.
    after_return: bool,
    /// The line this place is in, counted from 1.
    line: u32,
    row: Row,
    cells: CellsBuilder,
    /// The number of cells in the first row with a value.
    width: usize,
    uneven: Uneven,
    after_quote: Lines,
}

/// Where the last piece ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// In a line that is not data, with so many of them left.
    Skipped { left: u32 },
    /// Before a cell.
    Start,
    /// In a cell, or in the rest of a quoted one.
    Plain,
    /// After a quotation mark opened in this line.
    Quoted { opened: u32 },
    /// After the next mark, which closes the quotation unless one more follows.
    Closing { opened: u32 },
}

#[derive(Default)]
struct Row {
    line: u32,
    cells: usize,
}

#[derive(Default)]
struct Uneven {
    shorter: u64,
    longer: u64,
    lines: Lines,
}

impl CsvReader {
    pub fn new(separator: Option<u8>, skipped: u32) -> Self {
        Self {
            // Without a separator only the end of a line ends a value.
            separator: separator.unwrap_or(b'\n'),
            place: match skipped {
                0 => Place::Start,
                left => Place::Skipped { left },
            },
            after_return: false,
            line: 1,
            row: Row { line: 1, cells: 0 },
            cells: CellsBuilder::default(),
            width: 0,
            uneven: Uneven::default(),
            after_quote: Lines::default(),
        }
    }

    /// The start of a file read with this separator. The last row may have no line end.
    pub fn sample(text: &str, separator: u8, skipped: u32) -> Option<Self> {
        let mut reader = Self::new(Some(separator), skipped);
        let read = reader.take(text).and_then(|()| reader.take("\n"));
        read.is_ok().then_some(reader)
    }

    pub const fn line(&self) -> u32 {
        self.line
    }

    pub fn into_cells(self) -> Cells {
        self.cells.finish()
    }

    /// The number of cells in the first row, once it was read.
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Rows with a value, together with the header.
    pub fn rows(&self) -> u64 {
        self.cells.rows() as u64
    }

    pub const fn uneven_rows(&self) -> u64 {
        self.uneven.shorter + self.uneven.longer
    }

    pub fn take(&mut self, text: &str) -> Result<(), ReadProblem> {
        let bytes = text.as_bytes();
        let Some(first) = bytes.first() else {
            return Ok(());
        };
        let mut at = 0;
        if std::mem::take(&mut self.after_return) && *first == b'\n' {
            if matches!(self.place, Place::Quoted { .. }) {
                // Both signs belong to the value, but they end one line and not two.
                self.line -= 1;
            } else {
                at = 1;
            }
        }
        while at < bytes.len() {
            let is_quote = bytes[at] == QUOTE;
            at = match self.place {
                Place::Start if is_quote => {
                    self.place = Place::Quoted { opened: self.line };
                    at + 1
                }
                Place::Start | Place::Plain => self.plain(text, at)?,
                Place::Quoted { opened } => self.quoted(text, at, opened)?,
                Place::Closing { opened } if is_quote => {
                    self.cells.text("\"")?;
                    self.place = Place::Quoted { opened };
                    at + 1
                }
                Place::Closing { .. } => {
                    if ![self.separator, b'\n', b'\r'].contains(&bytes[at]) {
                        self.after_quote.add(self.line);
                    }
                    self.place = Place::Plain;
                    at
                }
                Place::Skipped { left } => self.skip(bytes, at, left),
            };
        }
        Ok(())
    }

    pub fn finish(mut self, layout: &Layout) -> Result<(Table, Vec<Note>), ReadProblem> {
        match self.place {
            Place::Quoted { opened } => return Err(ReadProblem::UnclosedQuote { line: opened }),
            Place::Start if self.row.cells == 0 => {}
            Place::Skipped { .. } => {}
            _ => {
                self.end_cell();
                self.end_row();
            }
        }
        let cells = self.cells.finish();
        let mut notes = Vec::new();
        let (table, names) = table(cells, layout, &mut notes)?;
        if !table.empty_rows().is_empty() {
            notes.push(Note::EmptyRows(table.empty_rows().clone()));
        }
        if !self.after_quote.is_empty() {
            notes.push(Note::TextAfterQuote(self.after_quote));
        }
        let Uneven {
            shorter,
            longer,
            lines,
        } = self.uneven;
        if !lines.is_empty() {
            notes.push(Note::UnevenRows {
                shorter,
                longer,
                lines,
            });
        }
        notes.extend(names);
        Ok((table, notes))
    }

    /// Reads cells without quotation marks, which is what most of a file is.
    fn plain(&mut self, text: &str, from: usize) -> Result<usize, ReadProblem> {
        let bytes = text.as_bytes();
        let mut at = from;
        loop {
            let Some(length) = memchr3(self.separator, b'\n', b'\r', &bytes[at..]) else {
                self.cells.text(&text[at..])?;
                self.place = Place::Plain;
                return Ok(bytes.len());
            };
            let end = at + length;
            self.cells.text(&text[at..end])?;
            self.end_cell();
            at = if matches!(bytes[end], b'\n' | b'\r') {
                self.end_row();
                self.after_line_end(bytes, end)
            } else {
                end + 1
            };
            if bytes.get(at).is_none_or(|&next| next == QUOTE) {
                self.place = Place::Start;
                return Ok(at);
            }
        }
    }

    /// Reads up to the next quotation mark. Two of them inside a quotation are one.
    fn quoted(&mut self, text: &str, from: usize, opened: u32) -> Result<usize, ReadProblem> {
        let rest = &text[from..];
        let mark = memchr(QUOTE, rest.as_bytes());
        let piece = &rest[..mark.unwrap_or(rest.len())];
        self.cells.text(piece)?;
        self.line = self.line.saturating_add(line_ends(piece.as_bytes()));
        if mark.is_none() {
            self.after_return = piece.ends_with('\r');
            return Ok(text.len());
        }
        self.place = Place::Closing { opened };
        Ok(from + piece.len() + 1)
    }

    fn skip(&mut self, bytes: &[u8], from: usize, left: u32) -> usize {
        let Some(length) = memchr2(b'\n', b'\r', &bytes[from..]) else {
            return bytes.len();
        };
        self.line = self.line.saturating_add(1);
        self.row.line = self.line;
        self.place = match left {
            0 | 1 => Place::Start,
            more => Place::Skipped { left: more - 1 },
        };
        self.after_line_end(bytes, from + length)
    }

    /// Windows ends a line with two signs, Linux and macOS with the second of them and very
    /// old Macs with the first.
    fn after_line_end(&mut self, bytes: &[u8], end: usize) -> usize {
        match &bytes[end..] {
            [b'\r', b'\n', ..] => end + 2,
            [b'\r'] => {
                self.after_return = true;
                end + 1
            }
            _ => end + 1,
        }
    }

    fn end_cell(&mut self) {
        self.cells.end_cell();
        self.row.cells += 1;
    }

    fn end_row(&mut self) {
        self.line = self.line.saturating_add(1);
        let next = Row {
            line: self.line,
            cells: 0,
        };
        let row = std::mem::replace(&mut self.row, next);
        let used = self.cells.end_row(row.line);
        if used == 0 {
            return;
        }
        if self.width == 0 {
            self.width = row.cells;
        }
        // Empty cells after the last column of the header hold nothing, so they do not count.
        let (shorter, longer) = (row.cells < self.width, used > self.width);
        if shorter || longer {
            self.uneven.shorter += u64::from(shorter);
            self.uneven.longer += u64::from(longer);
            self.uneven.lines.add(row.line);
        }
    }
}

/// The table with the notes about its names. What is doubtful about its first row goes to `doubts`.
fn table(
    cells: Cells,
    layout: &Layout,
    doubts: &mut Vec<Note>,
) -> Result<(Table, Vec<Note>), ReadProblem> {
    if layout.is_list {
        return Ok((Table::of_items(cells), Vec::new()));
    }
    match layout.header {
        Header::Absent => Table::without_header(cells),
        Header::First => {
            let below = layout.table_below.map(|line| Note::TitleAbove { line });
            doubts.extend(below.or_else(|| doubt(&cells)));
            Table::new(cells)
        }
        Header::In(line) => {
            let next = (cells.rows() > 0).then(|| cells.line(0));
            if next != Some(line) {
                return Err(ReadProblem::NoHeader { line, next });
            }
            Table::new(cells)
        }
    }
}

fn line_ends(text: &[u8]) -> u32 {
    let ends = memchr2_iter(b'\n', b'\r', text)
        .filter(|&i| text[i] == b'\n' || text.get(i + 1) != Some(&b'\n'))
        .count();
    u32::try_from(ends).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
