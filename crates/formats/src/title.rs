//! A title above a table. In `Sales report` over `Id;Price` the first row has one value, so no
//! sign splits the rows as they should be, and the whole file looks like a list. With a comma in
//! the title and in the amounts it looks like a table of two strange columns.

use compare_core::row_below_title;

use crate::csv::CsvReader;
use crate::separator::{COMMON, recognise};

/// Ends of lines in the text that is looked at. A title is short, and this is enough of the table
/// to see what separates its values.
const LOOKED_AT: usize = 200;

/// The line where a table seems to start in a text whose first row is not a part of it.
pub fn table_below(text: &str) -> Option<u32> {
    let end = text.match_indices(['\n', '\r']).nth(LOOKED_AT);
    let text = end.map_or(text, |(end, _)| &text[..end]);
    COMMON
        .into_iter()
        .filter_map(|sign| starts_in(text, sign))
        .min()
}

fn starts_in(text: &str, sign: u8) -> Option<u32> {
    let cells = CsvReader::sample(text, sign, 0)?.into_cells();
    let row = row_below_title(&cells)?;
    // `Smith, John` is a value with a comma in it. Between values nobody writes a space.
    let mut others = cells
        .columns()
        .iter()
        .skip(1)
        .map(|column| column.text(row));
    let line = cells.line(row);
    let is_alone = recognise(text, line - 1) == Ok(Some(sign));
    (is_alone && !others.any(|cell| cell.starts_with(' '))).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_found_above_a_long_table_too() {
        let rows = |last: usize| (1..last).map(|row| format!("{row};{row},50\n"));
        for last in [3, LOOKED_AT, LOOKED_AT * 3] {
            let text = "Sales, May\nId;Price\n".to_owned() + &rows(last).collect::<String>();
            assert_eq!(table_below(&text), Some(2), "{last}");
        }
    }

    #[test]
    fn a_table_below_a_title_is_found_and_a_list_is_not_one() {
        for (text, expected) in [
            ("Sales\nMay 2026\n\nId;Price\n1;5,50\n2;6,00\n", Some(4)),
            ("Sales\r\nId,Price\r\n1,5\r\n", Some(2)),
            ("Sales, May\nId;Price\n1;5,50\n2;6,00\n", Some(2)),
            // Values with another sign in them.
            ("Id,Tags\n1,a;b\n2,c;d;e\n3,f;g\n", None),
            ("Name\nSmith, John\nBrown, Ann\n", None),
            ("one\ntwo\nthree\n", None),
            // Only one row of a list has a comma.
            ("Berlin\nOslo\nNice,France\nRome\nLondon\n", None),
            ("", None),
        ] {
            assert_eq!(table_below(text), expected, "{text:?}");
        }
    }
}
