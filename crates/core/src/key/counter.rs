//! Columns that only count the rows of their file.

use crate::{ColumnPair, Side, Table};

/// Whether this column goes 1, 2, 3 from the first row to the last one, in both files. A real
/// number of a thing does so too, until a row is removed or the files are sorted another way.
pub fn only_counts(tables: [&Table; 2], pair: ColumnPair) -> bool {
    Side::BOTH.into_iter().all(|side| {
        let table = tables[side.index()];
        let number = |row| {
            let cell = table.cell(pair.of(side), row).trim();
            cell.strip_suffix('.').unwrap_or(cell).parse::<u64>().ok()
        };
        let mut before = None;
        (0..table.rows()).all(|row| {
            let now = number(row);
            let follows = before.is_none_or(|before: u64| now == before.checked_add(1));
            before = now;
            now.is_some() && follows
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::tests::table;

    #[test]
    fn numbers_of_rows_are_recognised() {
        let counts = |first: &str, second: &str| {
            let (first, second) = (table(first), table(second));
            let pair = ColumnPair {
                first: 0,
                second: 0,
            };
            only_counts([&first, &second], pair)
        };
        assert!(counts("No\n1.\n2.\n3.", "No\n8\n9\n10\n11"));
        for other in [
            "No\n1\n3",
            "No\n2\n1",
            "No\n1\n1",
            "No\nA1\nA2",
            "No\n18446744073709551615\n0",
        ] {
            assert!(!counts("No\n1\n2", other), "{other}");
            assert!(!counts(other, "No\n1\n2"), "{other}");
        }
    }
}
