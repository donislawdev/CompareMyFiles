//! Why there is no result.

use std::fmt::Write;
use std::io;
use std::path::Path;

use compare_engine::{
    ColumnPair, Comparison, KeyGuess, Kind, Ledger, PlanProblem, ReadProblem, Refusal, Side, Table,
    is_same_name,
};

use super::header::{self, Advice};
use super::{OUR_MISTAKE, command, list, partnered, sign, visible};
use crate::args::{EMPTY, HEADER_ROW, IGNORE_COLUMN, IN_ORDER, KEY, LIST, SAME_COLUMN, TOLERANCE};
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
        ReadProblem::Empty => format!(
            "it is empty. Give a file with a header and rows, or add {LIST} if it is a list without \
             any item"
        ),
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
        ReadProblem::NoHeader { line, next } => match next {
            Some(next) => format!(
                "line {line} has no names of columns. The next row with values starts in line \
                 {next}. If the names are there, give {next} after {HEADER_ROW}"
            ),
            None => format!(
                "it has no values in line {line} or below. Give the number of the line with the \
                 names of the columns after {HEADER_ROW}"
            ),
        },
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

pub fn wrong_settings(names: &[String; 2], comparison: &Comparison, refusal: &Refusal) -> String {
    let Refusal { tables, problems } = refusal;
    let advice = header::advice(names, comparison, tables.each_ref());
    let mut lines = Vec::new();
    // The names of the columns are shown once for each file, below everything that is wrong.
    let mut show = [false; 2];
    let mut unclear = Vec::new();
    let mut is_advised = false;
    for problem in problems {
        lines.extend(wrong_setting(names, tables.each_ref(), problem, &advice));
        match problem {
            PlanProblem::Unclear(one) => unclear.push(*one),
            PlanProblem::UnknownColumn { side, .. } | PlanProblem::UnclearColumn { side, .. } => {
                show[side.index()] = true;
            }
            PlanProblem::NoKey { .. } | PlanProblem::NothingInCommon => {
                show = [true; 2];
                is_advised = true;
            }
            PlanProblem::RepeatedKey { .. }
            | PlanProblem::RepeatedColumn { .. }
            | PlanProblem::UnclearKey { .. }
            | PlanProblem::IgnoredColumn { .. }
            | PlanProblem::NothingLeft
            | PlanProblem::OnlyForTables => {}
        }
    }
    lines.extend(super::unclear::unclear(names, tables, &unclear));
    if unclear.is_empty() && !is_advised {
        lines.extend(header::doubts(names, comparison));
    }
    for side in Side::BOTH
        .map(Side::index)
        .into_iter()
        .filter(|&side| show[side])
    {
        lines.push(format!(
            "Columns in '{}': {}",
            names[side],
            columns(&tables[side])
        ));
    }
    lines.join("\n")
}

/// Nothing for a question that is asked once for many columns.
fn wrong_setting(
    names: &[String; 2],
    tables: [&Table; 2],
    problem: &PlanProblem,
    advice: &Advice,
) -> Option<String> {
    let text = match problem {
        PlanProblem::Unclear(_) => return None,
        PlanProblem::OnlyForTables => format!(
            "error: '{TOLERANCE}' and '{EMPTY}' are for the values of a table, and these files are \
             lists: they have one value in each line. Leave these options out."
        ),
        PlanProblem::NothingInCommon => {
            let start = "error: no column is in both files, so there is nothing to compare.";
            let renamed = format!(
                "{start} If a column only has another name in the second file, give both names after \
                 {SAME_COLUMN}, the one in the first file first."
            );
            match advice {
                Advice::Likely(advice) => format!("{start}\n{advice}"),
                Advice::General(advice) => format!("{renamed}\n{advice}"),
                Advice::None => renamed,
            }
        }
        PlanProblem::NothingLeft => format!(
            "error: every column that is in both files is left out with {IGNORE_COLUMN}, so there \
             is nothing to compare. Keep at least one of them."
        ),
        PlanProblem::IgnoredColumn { name } => format!(
            "error: the column '{}' was given after {IGNORE_COLUMN}, so it cannot be given after \
             {KEY} or {SAME_COLUMN} too. Take one of them out.",
            visible(name)
        ),
        PlanProblem::NoKey { best, renamed } => no_key(names, tables, *best, *renamed, advice),
        PlanProblem::UnknownColumn { side, name } => {
            let i = side.index();
            let known = tables[i].names().iter().map(String::as_str);
            let hint = match closest(name, known) {
                Some(meant) => format!(" Did you mean '{}'?", visible(meant)),
                None if tables[1 - i].names().iter().any(|n| is_same_name(n, name)) => format!(
                    " If it has another name there, give both names after {SAME_COLUMN}, the one \
                     in the first file first."
                ),
                None => String::new(),
            };
            format!(
                "error: '{}' has no column '{}'.{hint}",
                names[i],
                visible(name)
            )
        }
        PlanProblem::UnclearColumn { side, name } => format!(
            "error: '{}' has more than one column like '{}'. Write the name exactly as in the file.",
            names[side.index()],
            visible(name)
        ),
        PlanProblem::RepeatedKey { name } => format!(
            "error: the column '{}' was given as the key twice.",
            visible(name)
        ),
        PlanProblem::RepeatedColumn { side, name } => format!(
            "error: the column '{}' of '{}' was given after {SAME_COLUMN} twice. A column can be \
             the same as one other column.",
            visible(name),
            names[side.index()]
        ),
        PlanProblem::UnclearKey { name } => format!(
            "error: '{}' is not clear as the key. Both files have such a column, but {SAME_COLUMN} \
             gives one of them another partner. Use the other name of the column you mean.",
            visible(name)
        ),
    };
    Some(text)
}

/// Nothing is guessed here. What the program noticed is said with the option that confirms it.
fn no_key(
    names: &[String; 2],
    tables: [&Table; 2],
    best: Option<KeyGuess>,
    renamed: Option<ColumnPair>,
    advice: &Advice,
) -> String {
    let mut text = "error: the program cannot tell which rows belong together. It looks for a \
                    column with a different value in each row, such as an ID, that has the same \
                    values in both files."
        .to_owned();
    if let Advice::Likely(advice) = advice {
        write!(text, "\n{advice}").expect("text in memory");
    } else if let Some(pair) = renamed {
        let [first, second] = [pair.first, pair.second];
        let (first, second) = (&tables[0].names()[first], &tables[1].names()[second]);
        write!(
            text,
            "\n'{}' in '{}' and '{}' in '{}' have such values. If they are one column, add {}",
            visible(first),
            names[0],
            visible(second),
            names[1],
            command::same_column(first, second)
        )
        .expect("text in memory");
    }
    if let Some(best) = best {
        let name = &tables[0].names()[best.pair.first];
        write!(
            text,
            "\nThe closest one is '{}', but by it only {} find a partner. If it is the right one, \
             add {}",
            visible(name),
            partnered(best, tables),
            command::key(name)
        )
        .expect("text in memory");
    }
    if let Advice::General(advice) = advice {
        write!(text, "\n{advice}").expect("text in memory");
    }
    let own_choice = format!(
        "\nTo choose the column yourself, add {KEY} with its name. When only several columns \
         together tell the rows apart, give {KEY} for each of them.\nIf the rows stand in the same \
         order in both files, {IN_ORDER} matches them without such a column."
    );
    text + &own_choice
}

fn columns(table: &Table) -> String {
    let shown = (0..table.names().len()).filter(|&column| !table.is_blank(column));
    let shown: Vec<&str> = shown.map(|column| table.names()[column].as_str()).collect();
    list(shown.into_iter())
}
