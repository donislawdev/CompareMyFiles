//! Whether the first row of a file is really the names of its columns. Nothing is decided here: a
//! person is told what looks wrong and how to say it.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::value::Value;
use crate::{Cells, Column, Note};

/// A title takes a few rows. A row further down is not looked at.
const LOOKED_AT: usize = 20;
/// A whole number of so many digits can be a year or a week, which is a common name of a column.
const SHORT: usize = 4;

/// What is doubtful about names of columns that nobody confirmed.
#[must_use]
pub fn doubt(cells: &Cells) -> Option<Note> {
    let title = row_below_title(cells).map(|row| Note::TitleAbove {
        line: cells.line(row),
    });
    let value = || {
        let value = data_in_header(cells)?.to_string();
        Some(Note::DataInHeader { value })
    };
    title.or_else(value)
}

/// The first row with a value in most of the columns, when the row at the start has one in few
/// of them. This is how a title above a table looks.
#[must_use]
pub fn row_below_title(cells: &Cells) -> Option<usize> {
    let columns = || used(cells);
    let all = columns().count();
    let is_most = |row: usize| {
        let filled = columns().filter(|column| !column.text(row).trim().is_empty());
        filled.count() * 2 > all
    };
    if all < 2 || is_most(0) {
        return None;
    }
    (1..cells.rows().min(LOOKED_AT)).find(|&row| is_most(row))
}

/// A value from the first row that is hardly a name: an amount, a date, a long number, or any
/// number in the first column. Years, months and numbers of weeks are names, and so are many
/// dates next to each other.
fn data_in_header(cells: &Cells) -> Option<&str> {
    if cells.rows() == 0 || used(cells).nth(1).is_none() {
        return None;
    }
    let first = || used(cells).map(|column| column.text(0));
    let named = used(cells).map(|column| column.cell(0));
    let values: Vec<(&str, Value)> = named
        .filter_map(|cell| Some((cell.text, Value::read(cell)?)))
        .collect();
    let dates = values
        .iter()
        .filter(|(_, value)| matches!(value, Value::Date(_)));
    let is_single_date = dates.take(2).count() == 1;
    let sure = values.iter().find(|(text, value)| match value {
        Value::Date(_) => is_single_date,
        Value::Number(_) => !is_short(text) && !is_month(text),
    });
    let start = || {
        let text = first().next()?;
        let is_only_numbers = first().all(|text| text.trim().is_empty() || is_short(text));
        (is_short(text) && !is_year(text) && !is_only_numbers).then_some(text)
    };
    sure.map(|(text, _)| *text).or_else(start)
}

fn used(cells: &Cells) -> impl Iterator<Item = &Column> {
    cells.columns().iter().filter(|column| !column.is_empty())
}

fn is_short(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.len() <= SHORT && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_year(text: &str) -> bool {
    text.trim()
        .parse()
        .is_ok_and(|year: u32| (1900..2200).contains(&year))
}

/// `01.2026` or `2026-01`, which can be read as a number too.
fn is_month(text: &str) -> bool {
    let is_number = |text: &str| {
        text.parse()
            .is_ok_and(|month: u8| (1..=12).contains(&month))
    };
    let parts = text.trim().split_once(['.', '-', '/']);
    parts.is_some_and(|(one, other)| {
        (is_number(one) && is_year(other)) || (is_year(one) && is_number(other))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::tests::cells;

    #[test]
    fn a_title_is_a_row_with_few_values_above_a_row_with_most() {
        for (text, expected) in [
            ("Report||\nMay||\nId|Name|Price\n1|Tea|2", Some(2)),
            // One more value next to the title, such as a date.
            ("Report||||May\nId|Name|Price|Note|Size\n1|Tea|2||", Some(1)),
            ("Id|Name|Price\n1|Tea|2", None),
            // One name is missing.
            ("Id||Price\n1|Tea|2", None),
            ("Report\nMay", None),
            ("Report||\nMay||\n||3\n|2|", None),
            ("", None),
        ] {
            assert_eq!(row_below_title(&cells(text)), expected, "{text:?}");
        }
    }

    #[test]
    fn a_row_far_down_is_no_header() {
        let far = "Note|\n".repeat(LOOKED_AT) + "Id|Name";
        assert_eq!(row_below_title(&cells(&far)), None);
    }

    #[test]
    fn a_value_among_the_names_is_noticed() {
        for (text, expected) in [
            ("1|Ann|12", Some("1")),
            ("Ann|12|5.50", Some("5.50")),
            ("Ann|Oslo|2026-01-03", Some("2026-01-03")),
            ("Ann|48123456789", Some("48123456789")),
            ("PL-1|Ann|12", None),
            ("Region|2024|2025", None),
            ("Region|01.2026|02.2026", None),
            ("Region|2026.01", None),
            ("2026|Jan|Feb", None),
            ("Name|1|2|3|31", None),
            ("1|2|3|4", None),
            ("Name|2026-01-01|2026-02-01", None),
            ("Id|Name", None),
            ("5.50", None),
            ("", None),
        ] {
            assert_eq!(data_in_header(&cells(text)), expected, "{text:?}");
        }
    }
}
