//! What was unusual about a sheet of a workbook.

use std::fmt::Display;

use compare_engine::{Form, Layout, Note, Places, Seen};

use super::{command, count, list, visible};

/// `4`, or `4, 7 and more`.
pub fn joined<T: Display>(seen: &Seen<T>) -> String {
    let mut shown: Vec<String> = seen.first.iter().map(ToString::to_string).collect();
    if seen.more {
        shown.push("more".to_owned());
    }
    match shown.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, others)) => format!("{} and {last}", others.join(", ")),
        None => String::new(),
    }
}

/// The names of the files, and of the sheets when two of one workbook are compared. Without them
/// nobody could tell what is said about which of the two.
pub fn told_apart(names: &[String; 2], layouts: [&Layout; 2]) -> [String; 2] {
    let [Form::Sheet { name: first }, Form::Sheet { name: second }] =
        layouts.map(|layout| &layout.form)
    else {
        return names.clone();
    };
    if names[0] != names[1] || first == second {
        return names.clone();
    }
    [first, second].map(|sheet| format!("{} [{}]", names[0], visible(sheet)))
}

/// Nothing for a note that a text can have too.
pub fn said(note: &Note, file: usize) -> Option<String> {
    let text = match note {
        Note::HiddenSheet => "this sheet is hidden in the workbook. It was compared, because no \
             other one has values"
            .to_owned(),
        Note::OtherSheets(names) => {
            let example = names.first().map_or("", String::as_str);
            let which = if names.len() == 1 {
                "it"
            } else {
                "one of them"
            };
            format!(
                "{} not compared: {}. Use {} to compare {which} instead",
                count(
                    names.len() as u64,
                    "hidden sheet with values was",
                    "hidden sheets with values were"
                ),
                list(names.iter().map(String::as_str)),
                command::sheet(file, example)
            )
        }
        Note::HiddenRows(rows) => {
            let places = joined(rows);
            let what = count(rows.count, "hidden row was", "hidden rows were");
            format!("{what} treated like the visible ones: {places}")
        }
        Note::HiddenColumns(columns) => {
            let places = joined(columns);
            let what = count(columns.count, "hidden column was", "hidden columns were");
            format!("{what} treated like the visible ones: {places}")
        }
        Note::MergedCells(areas) => format!(
            "{} of merged cells: {}. Only the first cell of an area has its value, and the others \
             are empty",
            count(areas.count, "area", "areas"),
            joined(areas)
        ),
        Note::NoResult(cells) => format!(
            "{} saved without a result, in {}. {} compared instead of it. To compare the results, \
             open the file in Excel and save it",
            count(cells.count, "formula was", "formulas were"),
            place(cells),
            if cells.count == 1 {
                "Its text was"
            } else {
                "Their text was"
            }
        ),
        Note::UnreadableCells(cells) => format!(
            "{} not be read and became '\u{FFFD}', in {}. The file is damaged there",
            count(cells.count, "value could", "values could"),
            place(cells)
        ),
        Note::UnknownFormats(cells) => format!(
            "{} a format that is missing from the file, in {}. If it is a date, it was compared as \
             a plain number",
            count(cells.count, "number has", "numbers have"),
            place(cells)
        ),
        Note::RepeatedCells(cells) => format!(
            "{} in the file more than once: {}. Only the last value was compared, as in Excel",
            count(cells.count, "cell is", "cells are"),
            joined(cells)
        ),
        _ => return None,
    };
    Some(text)
}

fn place(cells: &Places) -> String {
    let word = if cells.first.len() == 1 && !cells.more {
        "cell"
    } else {
        "cells"
    };
    format!("{word} {}", joined(cells))
}
