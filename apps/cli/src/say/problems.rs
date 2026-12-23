//! Why there is no result.

use std::io;
use std::path::Path;

use compare_engine::{Comparison, Kind, Ledger, PlanProblem, ReadProblem, Side, Table};

use super::{OUR_MISTAKE, list, sign, visible};
use crate::closest::closest;

/// The system answers in its own language, so our sentence goes first.
pub fn not_opened(name: &str, file: &Path, error: &io::Error) -> String {
    let reason = if file.is_dir() {
        "it is a folder. Give two files"
    } else {
        match error.kind() {
            io::ErrorKind::NotFound => "there is no such file. Check the name and the folder",
            io::ErrorKind::PermissionDenied => {
                "the system does not allow it. Check who may read it"
            }
            io::ErrorKind::OutOfMemory => "it does not fit in memory",
            _ => "the system refused. If another program uses it, close that program",
        }
    };
    let system = visible(&error.to_string());
    format!("error: cannot open '{name}': {reason}.\n  The system says: {system}")
}

pub fn not_read(name: &str, problem: ReadProblem) -> String {
    let reason = match problem {
        ReadProblem::Empty => "it is empty. Give a file with a header and rows".to_owned(),
        ReadProblem::UnclearSeparator { first, second } => {
            let (first, second) = (sign(first), sign(second));
            format!(
                "both {first} and {second} could stand between its values. Say which one it is, \
                 for example --separator {first}"
            )
        }
        ReadProblem::UnclosedQuote { line } => format!(
            "the quotation mark opened in line {line} is never closed, so the rest of the file \
             would be one value. Close it, or write a mark that belongs to the value twice"
        ),
        ReadProblem::TooLarge => "it is too large. One column can have up to 4 GB of text, and \
             the whole table up to 500 million cells"
            .to_owned(),
        ReadProblem::Unsupported(kind) => {
            let kind = match kind {
                Kind::Packed => "a packed file, like XLSX and ODS",
                Kind::OldExcel => "an old Office file, like XLS",
                Kind::Pdf => "a PDF",
                Kind::Markup => "a web page or XML, whatever its name says",
                Kind::NotText => "not a text, or it is badly damaged",
            };
            format!("it is {kind}. This version reads only CSV, so save the table as CSV first")
        }
    };
    format!("error: cannot read '{name}': {reason}.")
}

pub fn changed(name: &str) -> String {
    format!(
        "error: cannot read '{name}': it changed while it was being read. Run the comparison again \
         when no other program writes to it."
    )
}

pub fn not_written(error: &io::Error) -> String {
    let system = visible(&error.to_string());
    format!("error: the result could not be written.\n  The system says: {system}")
}

pub fn unbalanced(sums: &Ledger) -> String {
    format!("the rows do not add up: {sums:?}\n{OUR_MISTAKE}")
}

pub fn wrong_settings(
    names: &[String; 2],
    comparison: &Comparison,
    problems: &[PlanProblem],
) -> String {
    let tables = [&comparison.first.table, &comparison.second.table];
    let mut lines = Vec::new();
    // The names of the columns are shown once for each file, below everything that is wrong.
    let mut show = [false; 2];
    for problem in problems {
        lines.push(match problem {
            PlanProblem::NoKey => {
                show = [true; 2];
                "error: no key was given. Add --key with the name of the column that says which \
                 rows belong together, such as an ID."
                    .to_owned()
            }
            PlanProblem::UnknownColumn { side, name } => {
                let i = side.index();
                show[i] = true;
                let known = tables[i].names().iter().map(String::as_str);
                let hint = closest(name, known).map_or(String::new(), |name| {
                    format!(" Did you mean '{}'?", visible(name))
                });
                format!(
                    "error: '{}' has no column '{}'.{hint}",
                    names[i],
                    visible(name)
                )
            }
            PlanProblem::UnclearColumn { side, name } => {
                let i = side.index();
                show[i] = true;
                format!(
                    "error: '{}' has more than one column like '{}'. Write the name exactly as in \
                     the file.",
                    names[i],
                    visible(name)
                )
            }
            PlanProblem::RepeatedKey { name } => {
                format!(
                    "error: the column '{}' was given as the key twice.",
                    visible(name)
                )
            }
        });
    }
    for side in Side::BOTH
        .map(Side::index)
        .into_iter()
        .filter(|&side| show[side])
    {
        lines.push(format!(
            "Columns in '{}': {}",
            names[side],
            columns(tables[side])
        ));
    }
    lines.join("\n")
}

fn columns(table: &Table) -> String {
    let shown = (0..table.names().len()).filter(|&column| !table.is_blank(column));
    let shown: Vec<&str> = shown.map(|column| table.names()[column].as_str()).collect();
    list(shown.into_iter())
}
