//! From cells to a table, the same way for every format.

use compare_core::{Cells, Note, ReadProblem, Table, doubt};

use crate::Header;

/// Which row has the names, and what is known about it from the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub header: Header,
    pub is_list: bool,
    /// The line where a table seems to start, when it is not the first one.
    pub table_below: Option<u32>,
}

/// The table with the notes about its names. What is doubtful about its first row and the rows
/// without a value go to `notes`, because they belong before the other ones.
pub fn table(
    cells: Cells,
    rules: Rules,
    notes: &mut Vec<Note>,
) -> Result<(Table, Vec<Note>), ReadProblem> {
    let (table, names) = if rules.is_list {
        (list(cells)?, Vec::new())
    } else {
        match rules.header {
            Header::Absent => Table::without_header(cells)?,
            Header::First => {
                let below = rules.table_below.map(|line| Note::TitleAbove { line });
                notes.extend(below.or_else(|| doubt(&cells)));
                Table::new(cells)?
            }
            Header::In(line) => {
                let next = (cells.rows() > 0).then(|| cells.line(0));
                if next != Some(line) {
                    return Err(ReadProblem::NoHeader { line, next });
                }
                Table::new(cells)?
            }
        }
    };
    if !table.empty_rows().is_empty() {
        notes.push(Note::EmptyRows(table.empty_rows().clone()));
    }
    Ok((table, names))
}

/// A line of a text is always one item. A sheet has columns, and only one of them can hold them.
fn list(cells: Cells) -> Result<Table, ReadProblem> {
    let used = cells.columns().iter().filter(|column| !column.is_empty());
    let columns = used.count();
    if columns > 1 {
        return Err(ReadProblem::NotAList { columns });
    }
    Ok(Table::of_items(cells))
}
