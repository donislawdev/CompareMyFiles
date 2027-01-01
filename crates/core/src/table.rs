//! Cells with a header: every column gets one name that no other column has.

use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::{Cell, CellKind, Cells, Column, ColumnPair, Lines, Note, ReadProblem, Side};

/// Rows of values, most often under a header, or the items of a list. Taking the same cells for
/// a list does not copy them and does not read the file again.
#[derive(Debug, Clone)]
pub struct Table {
    cells: Arc<Cells>,
    names: Vec<String>,
    /// The first row with a value is the header, unless the file has none.
    header_rows: usize,
    is_list: bool,
}

impl Table {
    /// # Errors
    /// `Empty` when there is not even a header.
    pub fn new(cells: Cells) -> Result<(Self, Vec<Note>), ReadProblem> {
        if cells.rows() == 0 {
            return Err(ReadProblem::Empty);
        }
        let (names, notes) = name_columns(cells.columns());
        let table = Self {
            cells: Arc::new(cells),
            names,
            header_rows: 1,
            is_list: false,
        };
        Ok((table, notes))
    }

    /// A table without names of columns, so they are called by their letters.
    ///
    /// # Errors
    /// `Empty` when there is not even one row.
    pub fn without_header(cells: Cells) -> Result<(Self, Vec<Note>), ReadProblem> {
        if cells.rows() == 0 {
            return Err(ReadProblem::Empty);
        }
        let count = cells.columns().iter().filter(|c| c.is_empty()).count();
        let table = Self {
            names: (0..cells.columns().len()).map(letters).collect(),
            is_list: false,
            ..Self::of_items(cells)
        };
        let notes = (count > 0).then_some(Note::EmptyColumns { count });
        Ok((table, notes.into_iter().collect()))
    }

    /// A list: every row is an item, the first one too. Without a row it is an empty list.
    #[must_use]
    pub fn of_items(cells: Cells) -> Self {
        // The items of a sheet can stand in any of its columns.
        let names = (0..cells.columns().len().max(1)).map(letters).collect();
        Self {
            cells: Arc::new(cells),
            names,
            header_rows: 0,
            is_list: true,
        }
    }

    /// The same cells as a list and the column its items are in, when only one column has any.
    #[must_use]
    pub fn as_list(&self) -> Option<(Self, usize)> {
        let mut columns = (0..self.names.len()).filter(|&column| !self.is_blank(column));
        let column = columns.next().unwrap_or_default();
        let list = Self {
            cells: Arc::clone(&self.cells),
            names: (0..self.names.len()).map(letters).collect(),
            header_rows: 0,
            is_list: true,
        };
        columns.next().is_none().then_some((list, column))
    }

    /// Whether every row is an item, the first one too.
    #[must_use]
    pub const fn is_list(&self) -> bool {
        self.is_list
    }

    /// Rows that have a value, without the header.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.cells.rows() - self.header_rows
    }

    #[must_use]
    pub fn empty_rows(&self) -> &Lines {
        self.cells.empty_rows()
    }

    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// A column with neither a name nor a value is not a column of the table.
    #[must_use]
    pub fn is_blank(&self, column: usize) -> bool {
        let column = self.cells.columns().get(column);
        column.is_none_or(Column::is_empty)
    }

    #[must_use]
    pub fn text(&self, column: usize, row: usize) -> &str {
        self.cells.columns()[column].text(row + self.header_rows)
    }

    /// The text together with what the file says about it.
    #[must_use]
    #[inline]
    pub fn cell(&self, column: usize, row: usize) -> Cell<'_> {
        self.cells.columns()[column].cell(row + self.header_rows)
    }

    pub(crate) fn kind(&self, column: usize, row: usize) -> CellKind {
        self.cells.columns()[column].kind(row + self.header_rows)
    }

    /// Whether it comes from a sheet, which says what its cells hold.
    #[must_use]
    pub fn is_sheet(&self) -> bool {
        self.cells.have_kinds()
    }

    /// The line of the file this row starts in.
    #[must_use]
    pub fn line(&self, row: usize) -> u32 {
        self.cells.line(row + self.header_rows)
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

    pub fn text(self, side: Side, row: usize) -> &'a str {
        self.tables[side.index()].text(self.pair.of(side), row)
    }

    /// Whether both files say what their cells hold.
    pub fn is_in_sheets(self) -> bool {
        self.tables.iter().all(|table| table.is_sheet())
    }

    /// The cell when its text is already known.
    pub fn with_kind(self, side: Side, row: usize, text: &'a str) -> Cell<'a> {
        let kind = self.tables[side.index()].kind(self.pair.of(side), row);
        Cell { text, kind }
    }

    #[inline]
    pub fn cell(self, side: Side, row: usize) -> Cell<'a> {
        self.tables[side.index()].cell(self.pair.of(side), row)
    }
}

fn name_columns(columns: &[Column]) -> (Vec<String>, Vec<Note>) {
    let mut taken = BTreeSet::new();
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    let mut names = Vec::with_capacity(columns.len());
    let (mut blank, mut nameless, mut repeated) = (0, Vec::new(), Vec::new());
    for (i, column) in columns.iter().enumerate() {
        let written = column.text(0);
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
#[must_use]
pub fn letters(mut index: usize) -> String {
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

    pub(crate) fn cells(text: &str) -> Cells {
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

    #[test]
    fn a_table_without_names_has_its_first_row_as_data() {
        let (table, notes) = Table::without_header(cells("Tea||5|\n||6|")).expect("a row");
        assert_eq!(table.names(), ["A", "B", "C"]);
        assert_eq!((table.rows(), table.is_list()), (2, false));
        assert_eq!((table.text(0, 0), table.line(1)), ("Tea", 2));
        assert_eq!(notes, [Note::EmptyColumns { count: 1 }]);
        let nothing = Table::without_header(cells("\n")).err();
        assert_eq!(nothing, Some(ReadProblem::Empty));
    }

    #[test]
    fn a_list_has_no_header_and_can_be_empty() {
        let (list, column) = table("|Anna|\n|Jan|").as_list().expect("one column");
        assert_eq!((list.rows(), column), (2, 1));
        assert_eq!((list.text(1, 0), list.line(1)), ("Anna", 2));
        assert!(table("Id|Name\n1").as_list().is_none());
        let (none, column) = Table::of_items(cells("\n")).as_list().expect("a list");
        assert_eq!((none.rows(), none.names().len(), column), (0, 1, 0));
    }
}
