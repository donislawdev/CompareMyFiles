//! The cells of a sheet on their way into a table. Excel writes them in order, row after row. Other
//! programs do not have to, and then the cells wait until all of them are known.

use compare_core::{Cell, CellKind, Cells, CellsBuilder, Places, ReadProblem, letters};

/// How large a sheet of Excel can be.
pub const MOST_ROWS: u32 = 1 << 20;
pub const MOST_COLUMNS: u32 = 1 << 14;
/// Cells that can wait. Only a sheet that no known program writes has so many out of order.
const MOST_WAITING: usize = 50_000_000;

/// Where a cell is. The first row is 1, and the first column is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Address {
    pub row: u32,
    pub column: u32,
}

impl Address {
    /// `B7`, in capital or in small letters. Nothing for a place that no sheet has.
    pub fn read(text: &str) -> Option<Self> {
        let digits = text.find(|sign: char| !sign.is_ascii_alphabetic())?;
        let (name, row) = text.split_at(digits);
        if name.is_empty() || name.len() > 3 || !row.bytes().all(|sign| sign.is_ascii_digit()) {
            return None;
        }
        let add =
            |sum: u32, letter: u8| sum * 26 + u32::from(letter.to_ascii_uppercase() - b'A') + 1;
        let column = name.bytes().fold(0, add);
        let address = Self {
            row: row.parse().ok()?,
            column: column - 1,
        };
        address.is_in_sheet().then_some(address)
    }

    pub const fn is_in_sheet(self) -> bool {
        self.row >= 1 && self.row <= MOST_ROWS && self.column < MOST_COLUMNS
    }

    pub fn name(self) -> String {
        format!("{}{}", letters(self.column as usize), self.row)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Kept,
    /// A cell came after one that stands behind it in the sheet, or twice.
    Broken,
}

pub struct Rows {
    /// Rows above this one are no data.
    from: u32,
    cells: CellsBuilder,
    /// The last cell that came, with a value or not.
    last: Option<Address>,
    /// The row with values that is not ended yet.
    open: Option<u32>,
    /// The last row that was ended.
    ended: u32,
    waiting: Option<Waiting>,
}

/// Cells in the order in which they came.
#[derive(Default)]
struct Waiting {
    text: String,
    cells: Vec<Placed>,
}

struct Placed {
    address: Address,
    kind: CellKind,
    start: usize,
    end: usize,
}

impl Rows {
    /// `are_waiting` keeps the cells until the end and puts them in order.
    pub fn new(from: u32, are_waiting: bool) -> Self {
        Self {
            from,
            cells: CellsBuilder::default(),
            last: None,
            open: None,
            ended: from.saturating_sub(1),
            waiting: are_waiting.then(Waiting::default),
        }
    }

    pub const fn is_data(&self, address: Address) -> bool {
        address.row >= self.from
    }

    /// Takes the next cell. Cells above the first row of the data are left out.
    pub fn put(&mut self, address: Address, cell: Cell) -> Result<Order, ReadProblem> {
        if !self.is_data(address) {
            return Ok(Order::Kept);
        }
        if let Some(waiting) = &mut self.waiting {
            waiting.add(address, cell)?;
        } else if self.last.is_some_and(|last| address <= last) {
            return Ok(Order::Broken);
        } else {
            self.last = Some(address);
            self.add(address, cell)?;
        }
        Ok(Order::Kept)
    }

    /// Adds a cell that stands behind all the others.
    fn add(&mut self, address: Address, cell: Cell) -> Result<(), ReadProblem> {
        if cell.text.is_empty() {
            return Ok(());
        }
        if self.open != Some(address.row) {
            self.end_row();
            // Nothing stands in these rows, and a value comes after them.
            for row in self.ended + 1..address.row {
                self.cells.end_row(row);
            }
            self.open = Some(address.row);
        }
        self.cells.put(address.column as usize, cell)
    }

    fn end_row(&mut self) {
        if let Some(row) = self.open.take() {
            self.cells.end_row(row);
            self.ended = row;
        }
    }

    /// The cells, and those that stood in the file more than once.
    pub fn finish(mut self) -> Result<(Cells, Places), ReadProblem> {
        let mut repeated = Places::default();
        if let Some(mut waiting) = self.waiting.take() {
            // Cells with one address stay in the order of the file, so the last one is the last here.
            waiting.cells.sort_by_key(|placed| placed.address);
            let mut placed = waiting.cells.iter().peekable();
            while let Some(cell) = placed.next() {
                if placed
                    .peek()
                    .is_some_and(|next| next.address == cell.address)
                {
                    repeated.add_with(|| cell.address.name());
                    continue;
                }
                let text = &waiting.text[cell.start..cell.end];
                let kind = cell.kind;
                self.add(cell.address, Cell { text, kind })?;
            }
        }
        self.end_row();
        Ok((self.cells.finish(), repeated))
    }
}

impl Waiting {
    fn add(&mut self, address: Address, cell: Cell) -> Result<(), ReadProblem> {
        if self.cells.len() == MOST_WAITING {
            return Err(ReadProblem::TooLarge);
        }
        let start = self.text.len();
        self.text.push_str(cell.text);
        self.cells.push(Placed {
            address,
            kind: cell.kind,
            start,
            end: self.text.len(),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str) -> Address {
        Address::read(name).expect("an address")
    }

    #[test]
    fn an_address_is_read_and_written() {
        for (name, row, column) in [
            ("A1", 1, 0),
            ("Z9", 9, 25),
            ("AA10", 10, 26),
            ("XFD1048576", MOST_ROWS, 16_383),
        ] {
            assert_eq!(at(name), Address { row, column }, "{name}");
            assert_eq!(at(name).name(), name);
        }
        assert_eq!(at("b7"), at("B7"));
        for text in [
            "",
            "A",
            "7",
            "A0",
            "7A",
            "A1B",
            "A-1",
            "$A$1",
            "XFE1",
            "A1048577",
            "ZZZZ1",
            "A99999999999",
            "\u{c4}1",
        ] {
            assert_eq!(Address::read(text), None, "{text}");
        }
    }

    /// The number of a row and its texts.
    type Line = (u32, Vec<String>);

    fn read(cells: &[(&str, &str)], from: u32, are_waiting: bool) -> Option<Vec<Line>> {
        let mut rows = Rows::new(from, are_waiting);
        for (name, text) in cells {
            let is_in_order = rows.put(at(name), Cell::written(text)).expect("small");
            if is_in_order == Order::Broken {
                return None;
            }
        }
        let (cells, _) = rows.finish().expect("small");
        let texts = |row| {
            cells
                .columns()
                .iter()
                .map(|c| c.text(row).to_owned())
                .collect()
        };
        Some(
            (0..cells.rows())
                .map(|row| (cells.line(row), texts(row)))
                .collect(),
        )
    }

    #[test]
    fn cells_in_any_order_give_the_same_rows() {
        let ordered = [("B2", "b"), ("C2", "c"), ("A5", "a"), ("C5", "d")];
        let mixed = [
            ("C5", "d"),
            ("A5", "a"),
            ("C2", "x"),
            ("B2", "b"),
            ("C2", "c"),
        ];
        let expected = vec![
            (2, vec![String::new(), "b".to_owned(), "c".to_owned()]),
            (5, vec!["a".to_owned(), String::new(), "d".to_owned()]),
        ];
        assert_eq!(read(&ordered, 1, false), Some(expected.clone()));
        assert_eq!(read(&ordered, 1, true), Some(expected.clone()));
        assert_eq!(read(&mixed, 1, false), None);
        assert_eq!(read(&mixed, 1, true), Some(expected.clone()));
        assert_eq!(read(&mixed, 3, true), Some(expected[1..].to_vec()));
        assert_eq!(read(&[("A1", "a"), ("A1", "")], 1, true), Some(Vec::new()));
        assert_eq!(read(&[("A1", "a"), ("A1", "")], 1, false), None);
    }

    #[test]
    fn empty_rows_count_only_above_a_value() {
        let mut rows = Rows::new(2, false);
        for (name, text) in [
            ("A1", "title"),
            ("A4", "a"),
            ("A6", ""),
            ("A7", "b"),
            ("A9", ""),
        ] {
            assert_eq!(rows.put(at(name), Cell::written(text)), Ok(Order::Kept));
        }
        let (cells, repeated) = rows.finish().expect("small");
        assert_eq!(cells.empty_rows().first, [2, 3, 5, 6]);
        assert_eq!((cells.rows(), repeated.count), (2, 0));
    }
}
