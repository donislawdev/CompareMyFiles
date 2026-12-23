//! Cells with a header: every column gets one name that no other column has.

use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{Cells, Column, ColumnPair, Lines, Note, ReadProblem, Side};

/// The first row with a value is the header. Choosing another one will not read the file again,
/// because the cells stay as they are.
const HEADER_ROWS: usize = 1;

#[derive(Debug)]
pub struct Table {
    cells: Cells,
    names: Vec<String>,
}

impl Table {
    /// # Errors
    /// `Empty` when there is not even a header.
    pub fn new(cells: Cells) -> Result<(Self, Vec<Note>), ReadProblem> {
        if cells.rows() < HEADER_ROWS {
            return Err(ReadProblem::Empty);
        }
        let (names, notes) = name_columns(cells.columns());
        Ok((Self { cells, names }, notes))
    }

    /// Rows below the header that have a value.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.cells.rows() - HEADER_ROWS
    }

    #[must_use]
    pub const fn empty_rows(&self) -> &Lines {
        self.cells.empty_rows()
    }

    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// A column with neither a name nor a value is not a column of the table.
    #[must_use]
    pub fn is_blank(&self, column: usize) -> bool {
        self.cells.columns()[column].is_empty()
    }

    #[must_use]
    pub fn cell(&self, column: usize, row: usize) -> &str {
        self.cells.columns()[column].cell(row + HEADER_ROWS)
    }

    /// The line of the file this row starts in.
    #[must_use]
    pub fn line(&self, row: usize) -> u32 {
        self.cells.line(row + HEADER_ROWS)
    }
}

/// One column of both files.
#[derive(Clone, Copy)]
pub struct PairedColumn<'a> {
    pub tables: [&'a Table; 2],
    pub pair: ColumnPair,
}

impl<'a> PairedColumn<'a> {
    pub fn rows(self, side: Side) -> usize {
        self.tables[side.index()].rows()
    }

    pub fn cell(self, side: Side, row: usize) -> &'a str {
        self.tables[side.index()].cell(self.pair.of(side), row)
    }
}

fn name_columns(columns: &[Column]) -> (Vec<String>, Vec<Note>) {
    let mut taken = BTreeSet::new();
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    let mut names = Vec::with_capacity(columns.len());
    let (mut blank, mut nameless, mut repeated) = (0, Vec::new(), Vec::new());
    for (i, column) in columns.iter().enumerate() {
        let written = column.cell(0);
        let has_name = !written.trim().is_empty();
        let wanted = if has_name {
            written.to_string()
        } else {
            letters(i)
        };
        let count = uses.entry(wanted.clone()).or_insert(0);
        let mut name = wanted.clone();
        while !taken.insert(name.clone()) {
            *count = (*count).max(1) + 1;
            name = format!("{wanted} ({count})");
        }
        if column.is_empty() {
            blank += 1;
        } else if !has_name {
            nameless.push(name.clone());
        } else if *count == 2 {
            repeated.push(wanted);
        }
        names.push(name);
    }
    let mut notes = Vec::new();
    if blank > 0 {
        notes.push(Note::EmptyColumns { count: blank });
    }
    if let Some(first) = nameless.first() {
        let (count, first) = (nameless.len(), first.clone());
        notes.push(Note::NamelessColumns { count, first });
    }
    if let Some(first) = repeated.first() {
        let (count, first) = (repeated.len(), first.clone());
        notes.push(Note::RepeatedNames { count, first });
    }
    (names, notes)
}

/// The name Excel gives to a column: A, B, up to Z, then AA.
fn letters(mut index: usize) -> String {
    const LETTERS: &[u8; 26] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut reversed = Vec::new();
    loop {
        reversed.push(char::from(LETTERS[index % 26]));
        if index < 26 {
            return reversed.iter().rev().collect();
        }
        index = index / 26 - 1;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::CellsBuilder;

    /// A table from lines with values split by `|`.
    pub(crate) fn table(text: &str) -> Table {
        Table::new(cells(text)).expect("a header").0
    }

    fn cells(text: &str) -> Cells {
        let mut builder = CellsBuilder::default();
        for (row, line) in text.lines().zip(1..) {
            for cell in row.split('|') {
                builder.text(cell).expect("small");
                builder.end_cell();
            }
            builder.end_row(line);
        }
        builder.finish()
    }

    #[test]
    fn letters_are_the_ones_of_excel() {
        let names = [0, 25, 26, 51, 52, 701, 702, 16383].map(letters);
        assert_eq!(names, ["A", "Z", "AA", "AZ", "BA", "ZZ", "AAA", "XFD"]);
    }

    #[test]
    fn every_column_has_its_own_name() {
        let (table, notes) = Table::new(cells("Id|Price|Price|| |Price (2)|Price|\n1|2|3||5|6|7|"))
            .expect("a header");
        assert_eq!(
            table.names(),
            [
                "Id",
                "Price",
                "Price (2)",
                "D",
                "E",
                "Price (2) (2)",
                "Price (3)"
            ]
        );
        assert_eq!(
            notes,
            [
                Note::EmptyColumns { count: 1 },
                Note::NamelessColumns {
                    count: 1,
                    first: "E".into()
                },
                Note::RepeatedNames {
                    count: 2,
                    first: "Price".into()
                },
            ]
        );
    }

    #[test]
    fn a_header_alone_is_a_table_and_nothing_is_not() {
        assert_eq!(table("Id|Name").rows(), 0);
        assert_eq!(Table::new(cells("\n|\n")).err(), Some(ReadProblem::Empty));
    }
}
