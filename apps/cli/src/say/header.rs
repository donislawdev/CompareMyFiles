//! What is said about the row with the names of the columns.

use compare_engine::{Comparison, File, Header, Note, Side, Table, is_same_name};

use super::{FILES, command, example, line_word};
use crate::args::{HEADER_ROW, LIST, NO_HEADER, SAME_COLUMN};

/// More columns than this are not worth copying one by one.
const COPIED: usize = 12;

/// What looks wrong about the first row of a file, each with the option that says how it is. In
/// identical files it changes nothing.
pub fn doubts(names: &[String; 2], comparison: &Comparison) -> Vec<String> {
    let files = [&comparison.first, &comparison.second];
    let all = Side::BOTH.map(Side::index).into_iter().flat_map(|i| {
        let word = line_word(&files[i].table);
        let said = files[i]
            .notes
            .iter()
            .filter_map(move |note| doubt(note, i, word));
        said.map(move |said| format!("{}: {said}", names[i]))
    });
    all.filter(|_| !comparison.identical).collect()
}

fn doubt(note: &Note, file: usize, word: &str) -> Option<String> {
    let option = format!("{HEADER_ROW} {}", FILES[file]);
    match note {
        Note::TitleAbove { line } => Some(format!(
            "the table seems to start in {word} {line}, below a title. If the names of the columns \
             are there, add {option}={line}"
        )),
        Note::DataInHeader { value } => Some(format!(
            "the first row was taken for the names of the columns, so it was not compared, but \
             '{}' does not look like a name. If the file has no names of columns, add \
             {option}={NO_HEADER}",
            example::shorten(value, 0, false)
        )),
        _ => None,
    }
}

/// Where the names are, when somebody said it.
pub fn place(file: &File) -> Option<String> {
    let word = line_word(&file.table);
    match file.layout.header {
        Header::First | Header::In(0 | 1) => None,
        Header::In(2) => Some(format!(
            "{word} 1, above the names of the columns, was not compared"
        )),
        Header::In(line) => Some(format!(
            "{word}s 1 to {}, above the names of the columns, were not compared",
            line - 1
        )),
        Header::Absent => Some(
            "read as a file without names of columns, so they are called by their letters, as in \
             Excel"
                .into(),
        ),
    }
}

/// What to do when the columns of two files do not lead to a comparison.
pub enum Advice {
    None,
    /// This is most likely the reason, so nothing else has to be tried first.
    Likely(String),
    General(String),
}

pub fn advice(names: &[String; 2], comparison: &Comparison, tables: [&Table; 2]) -> Advice {
    let doubts = doubts(names, comparison);
    if !doubts.is_empty() {
        return Advice::Likely(doubts.join("\n"));
    }
    if !have_no_name_in_common(tables) {
        return Advice::None;
    }
    let files = [&comparison.first, &comparison.second];
    let without = files.map(|file| file.layout.header == Header::Absent);
    let Some(nameless) = without.iter().position(|is_without| *is_without) else {
        return Advice::General(format!(
            "The first row of a table has to have the names of its columns. For a file without \
             such a row there is {HEADER_ROW} {NO_HEADER}. If these files are lists instead, with \
             one item in each line or row, add {LIST}"
        ));
    };
    let start = format!(
        "'{}' has no names of columns, so they are called by their letters.",
        names[nameless]
    );
    let used = tables.map(|table| {
        let columns = (0..table.names().len()).filter(|&column| !table.is_blank(column));
        columns
            .map(|column| table.names()[column].as_str())
            .collect::<Vec<_>>()
    });
    let is_even = used[0].len() == used[1].len() && used[0].len() <= COPIED;
    let pairs = used[0].iter().copied().zip(used[1].iter().copied());
    match command::same_columns(pairs).filter(|_| is_even) {
        Some(options) => Advice::Likely(format!(
            "{start} If the columns stand in the same order in both files, add {options}"
        )),
        None => Advice::General(format!(
            "{start} Say which column is which: give both names after {SAME_COLUMN}, the one in the \
             first file first, once for each column"
        )),
    }
}

/// Whether the first lines look like anything but the headers of two similar tables. In a very wide
/// table nobody would take a line for an item.
fn have_no_name_in_common(tables: [&Table; 2]) -> bool {
    const WIDE: usize = 50;
    let [first, second] = tables.map(Table::names);
    let is_wide = first.len().max(second.len()) > WIDE;
    let is_in_second = |name: &String| second.iter().any(|other| is_same_name(name, other));
    !is_wide && !first.iter().any(is_in_second)
}
