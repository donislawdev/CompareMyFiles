//! The cells of one sheet, column by column, exactly as they are written in the file.
//!
//! A column is one long text and the places where its cells end. A million rows of twenty
//! columns are twenty million cells, and a text of its own for each would cost about fifty
//! bytes more per cell. A column also stops at its last value, so one value in a far corner
//! of a sheet does not fill the memory with empty cells.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{Cell, CellKind, Lines, ReadProblem};

/// Excel stops at 16 384. More than this is a damaged or a hostile file.
const MAX_COLUMNS: usize = 1 << 20;
/// Cells and the gaps before them, 4 bytes each. A file of one megabyte can ask for a
/// hundred gigabytes of gaps, so they have a limit of their own.
const MAX_SLOTS: usize = 500_000_000;

#[derive(Debug, Default)]
pub struct Column {
    text: String,
    ends: Vec<u32>,
    /// Empty when the file says nothing about its cells, as every text file.
    kinds: Vec<CellKind>,
}

impl Column {
    /// The cell as written in the file. A row after the last value of the column is empty.
    #[must_use]
    pub fn text(&self, row: usize) -> &str {
        let Some(&end) = self.ends.get(row) else {
            return "";
        };
        let start = row.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.text[start as usize..end as usize]
    }

    #[must_use]
    #[inline]
    pub fn cell(&self, row: usize) -> Cell<'_> {
        Cell {
            text: self.text(row),
            kind: self.kind(row),
        }
    }

    pub(crate) fn kind(&self, row: usize) -> CellKind {
        self.kinds.get(row).copied().unwrap_or_default()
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
    empty_rows: Lines,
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
    pub const fn empty_rows(&self) -> &Lines {
        &self.empty_rows
    }

    /// Whether the file says what its cells hold.
    #[must_use]
    pub fn have_kinds(&self) -> bool {
        self.columns.iter().any(|column| !column.kinds.is_empty())
    }
}

/// Takes cells in the order of the file. A cell may come in pieces.
pub struct CellsBuilder {
    columns: Vec<Column>,
    lines: Vec<u32>,
    empty_rows: Lines,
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
            empty_rows: Lines::default(),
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
    pub fn text(&mut self, piece: &str) -> Result<(), ReadProblem> {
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
        text.push_str(piece);
        Ok(())
    }

    /// The first text of a cell makes its column as long as the rows before it.
    fn open_cell(&mut self) -> Result<(), ReadProblem> {
        if self.column >= MAX_COLUMNS {
            return Err(ReadProblem::TooLarge);
        }
        if self.columns.len() <= self.column {
            self.columns.resize_with(self.column + 1, Column::default);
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

    /// Adds a whole cell of a sheet, which can leave out the empty ones before it. The columns of a
    /// row come in their order.
    ///
    /// # Errors
    /// `TooLarge` when the table outgrows its limits.
    pub fn put(&mut self, column: usize, cell: Cell) -> Result<(), ReadProblem> {
        debug_assert!(column >= self.column, "cells come in their order");
        self.column = column;
        self.text(cell.text)?;
        if self.in_cell {
            let kinds = &mut self.columns[column].kinds;
            kinds.resize(self.lines.len(), CellKind::default());
            kinds.push(cell.kind);
        }
        self.end_cell();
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
            self.empty_rows.add(line);
        }
        self.column = 0;
        width
    }

    /// Rows with a value so far.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub fn finish(self) -> Cells {
        Cells {
            columns: self.columns,
            lines: self.lines,
            empty_rows: self.empty_rows,
        }
    }
}

/// `text` keeps a column below 4 GB, so its length always fits.
fn position(text: &str) -> u32 {
    u32::try_from(text.len()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(rows: &[&[&str]]) -> Result<Cells, ReadProblem> {
        let mut builder = CellsBuilder::default();
        for (row, line) in rows.iter().zip(1..) {
            for cell in *row {
                builder.text(cell)?;
                builder.end_cell();
            }
            builder.end_row(line);
        }
        Ok(builder.finish())
    }

    #[test]
    fn a_value_far_away_leaves_the_rest_empty() {
        let cells = build(&[&["a"], &[""], &["", "", "z"]]).expect("small");
        assert_eq!((cells.rows(), &cells.empty_rows().first[..]), (2, &[2][..]));
        assert_eq!(cells.line(1), 3);
        let row = |r| {
            cells
                .columns()
                .iter()
                .map(|c| c.text(r))
                .collect::<Vec<_>>()
        };
        assert_eq!(row(0), ["a", "", ""]);
        assert_eq!(row(1), ["", "", "z"]);
        assert_eq!(cells.columns()[0].text(99), "");
    }

    #[test]
    fn a_sheet_says_what_its_cells_hold() {
        let mut builder = CellsBuilder::default();
        let number = |text| Cell {
            text,
            kind: CellKind::Number,
        };
        builder.put(1, Cell::written("a")).expect("small");
        builder.end_row(1);
        builder.put(0, number("7")).expect("small");
        builder.put(1, number("")).expect("small");
        builder.put(3, number("8")).expect("small");
        assert_eq!(builder.end_row(2), 4);
        let cells = builder.finish();
        let kinds = |row| [0, 1, 2, 3].map(|column: usize| cells.columns()[column].cell(row).kind);
        assert!(cells.have_kinds());
        assert_eq!(kinds(0), [CellKind::Written; 4]);
        let (none, number) = (CellKind::Written, CellKind::Number);
        assert_eq!(kinds(1), [number, none, none, number]);
        assert_eq!(cells.columns()[3].text(1), "8");
        assert!(!build(&[&["7"]]).expect("small").have_kinds());
    }

    #[test]
    fn gaps_have_a_limit() {
        // Three rows of one cell take three places, and a new column in the fourth takes four.
        let fourth_row = |room| {
            let mut builder = CellsBuilder::with_room(room);
            for line in 1..=3 {
                builder.text("x").expect("room for three");
                builder.end_cell();
                builder.end_row(line);
            }
            builder.end_cell();
            builder.text("y")
        };
        assert_eq!(fourth_row(7), Ok(()));
        assert_eq!(fourth_row(6), Err(ReadProblem::TooLarge));
    }
}
