//! The cells of one sheet, column by column, exactly as they are written in the file.
//!
//! A column is one long text and the places where its cells end. A million rows of twenty
//! columns are twenty million cells, and a text of its own for each would cost about fifty
//! bytes more per cell. A column also stops at its last value, so one value in a far corner
//! of a sheet does not fill the memory with empty cells.

use alloc::string::String;
use alloc::vec::Vec;

use crate::ReadProblem;

/// Excel stops at 16 384. More than this is a damaged or a hostile file.
const MAX_COLUMNS: usize = 1 << 20;
/// Cells and the gaps before them, 4 bytes each. A file of one megabyte can ask for a
/// hundred gigabytes of gaps, so they have a limit of their own.
const MAX_SLOTS: usize = 500_000_000;

#[derive(Debug, Default)]
pub struct Column {
    text: String,
    ends: Vec<u32>,
}

impl Column {
    /// The cell as written in the file. A row after the last value of the column is empty.
    #[must_use]
    pub fn cell(&self, row: usize) -> &str {
        let Some(&end) = self.ends.get(row) else {
            return "";
        };
        let start = row.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.text[start as usize..end as usize]
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

#[derive(Debug)]
pub struct Cells {
    columns: Vec<Column>,
    /// The line of the file each row starts in, counted from 1.
    lines: Vec<u32>,
    empty_rows: u64,
}

impl Cells {
    #[must_use]
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    /// Rows with at least one value.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub fn line(&self, row: usize) -> u32 {
        self.lines[row]
    }

    /// Rows without a value. They are counted here and stored nowhere.
    #[must_use]
    pub fn empty_rows(&self) -> u64 {
        self.empty_rows
    }
}

#[derive(Default)]
struct Growing {
    text: Vec<u8>,
    ends: Vec<u32>,
}

/// Takes cells in the order of the file. A cell may come in pieces.
pub struct CellsBuilder {
    columns: Vec<Growing>,
    lines: Vec<u32>,
    empty_rows: u64,
    slots_left: usize,
    column: usize,
    in_cell: bool,
    row_width: usize,
}

impl Default for CellsBuilder {
    fn default() -> Self {
        Self::with_room(MAX_SLOTS)
    }
}

impl CellsBuilder {
    fn with_room(slots_left: usize) -> Self {
        Self {
            columns: Vec::new(),
            lines: Vec::new(),
            empty_rows: 0,
            slots_left,
            column: 0,
            in_cell: false,
            row_width: 0,
        }
    }

    /// Adds text to the current cell.
    ///
    /// # Errors
    /// `TooLarge` when the table outgrows its limits.
    pub fn text(&mut self, piece: &[u8]) -> Result<(), ReadProblem> {
        if piece.is_empty() {
            return Ok(());
        }
        if !self.in_cell {
            self.open_cell()?;
        }
        let text = &mut self.columns[self.column].text;
        let room = u32::MAX as usize - text.len();
        if piece.len() > room {
            return Err(ReadProblem::TooLarge);
        }
        text.extend_from_slice(piece);
        Ok(())
    }

    /// The first text of a cell makes its column as long as the rows before it.
    fn open_cell(&mut self) -> Result<(), ReadProblem> {
        if self.column >= MAX_COLUMNS {
            return Err(ReadProblem::TooLarge);
        }
        if self.columns.len() <= self.column {
            self.columns.resize_with(self.column + 1, Growing::default);
        }
        let rows = self.lines.len();
        let column = &mut self.columns[self.column];
        let needed = rows - column.ends.len() + 1;
        self.slots_left = self
            .slots_left
            .checked_sub(needed)
            .ok_or(ReadProblem::TooLarge)?;
        column.ends.resize(rows, position(&column.text));
        self.in_cell = true;
        self.row_width = self.column + 1;
        Ok(())
    }

    pub fn end_cell(&mut self) {
        if self.in_cell {
            let column = &mut self.columns[self.column];
            column.ends.push(position(&column.text));
            self.in_cell = false;
        }
        self.column += 1;
    }

    /// Ends the row that started in this line. Returns how many cells it has up to its last
    /// value, so an empty row gives 0.
    pub fn end_row(&mut self, line: u32) -> usize {
        let width = core::mem::take(&mut self.row_width);
        if width > 0 {
            self.lines.push(line);
        } else {
            self.empty_rows += 1;
        }
        self.column = 0;
        width
    }

    /// # Errors
    /// `NotUtf8` with the first line that is not text in UTF-8.
    pub fn finish(self) -> Result<Cells, ReadProblem> {
        let mut columns = Vec::with_capacity(self.columns.len());
        let mut first_bad: Option<u32> = None;
        for Growing { text, ends } in self.columns {
            match checked(text, &ends) {
                Ok(text) => columns.push(Column { text, ends }),
                Err(row) => {
                    let line = self.lines[row];
                    first_bad = Some(first_bad.map_or(line, |seen| seen.min(line)));
                }
            }
        }
        match first_bad {
            Some(line) => Err(ReadProblem::NotUtf8 { line }),
            None => Ok(Cells {
                columns,
                lines: self.lines,
                empty_rows: self.empty_rows,
            }),
        }
    }
}

/// `text` keeps a column below 4 GB, so its length always fits.
fn position(text: &[u8]) -> u32 {
    u32::try_from(text.len()).unwrap_or(u32::MAX)
}

/// The text of a column, or the first row that is not UTF-8.
fn checked(text: Vec<u8>, ends: &[u32]) -> Result<String, usize> {
    let row_of = |at: usize| ends.partition_point(|&end| end as usize <= at);
    let text = String::from_utf8(text).map_err(|e| row_of(e.utf8_error().valid_up_to()))?;
    // Half a letter at the end of one cell and the other half in the next one are correct
    // together and wrong apart.
    if !text.is_ascii() {
        let cut = ends
            .iter()
            .position(|&end| !text.is_char_boundary(end as usize));
        if let Some(row) = cut {
            return Err(row);
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(rows: &[&[&[u8]]]) -> Result<Cells, ReadProblem> {
        let mut builder = CellsBuilder::default();
        for (row, line) in rows.iter().zip(1..) {
            for cell in *row {
                builder.text(cell)?;
                builder.end_cell();
            }
            builder.end_row(line);
        }
        builder.finish()
    }

    #[test]
    fn a_value_far_away_leaves_the_rest_empty() {
        let cells = build(&[&[b"a"], &[b""], &[b"", b"", b"z"]]).expect("small");
        assert_eq!((cells.rows(), cells.empty_rows()), (2, 1));
        assert_eq!(cells.line(1), 3);
        let row = |r| {
            cells
                .columns()
                .iter()
                .map(|c| c.cell(r))
                .collect::<Vec<_>>()
        };
        assert_eq!(row(0), ["a", "", ""]);
        assert_eq!(row(1), ["", "", "z"]);
        assert_eq!(cells.columns()[0].cell(99), "");
    }

    #[test]
    fn a_letter_cut_in_half_by_two_rows_is_found() {
        assert_eq!(
            build(&[&[b"ok"], &[b"\xC4"], &[b"\x85"]]).err(),
            Some(ReadProblem::NotUtf8 { line: 2 })
        );
        assert_eq!(
            build(&[&[b"ok", b"\xFF"], &[b"\xFF"]]).err(),
            Some(ReadProblem::NotUtf8 { line: 1 })
        );
    }

    #[test]
    fn gaps_have_a_limit() {
        // Three rows of one cell take three places, and a new column in the fourth takes four.
        let fourth_row = |room| {
            let mut builder = CellsBuilder::with_room(room);
            for line in 1..=3 {
                builder.text(b"x").expect("room for three");
                builder.end_cell();
                builder.end_row(line);
            }
            builder.end_cell();
            builder.text(b"y")
        };
        assert_eq!(fourth_row(7), Ok(()));
        assert_eq!(fourth_row(6), Err(ReadProblem::TooLarge));
    }
}
