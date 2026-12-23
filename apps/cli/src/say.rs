//! Every sentence of the command line. The engine gives codes and numbers, and here they
//! become text. It is always English and never depends on the language of the system.

use std::fmt::Write;
use std::io;
use std::path::Path;

use compare_engine::{
    Comparison, Kind, Ledger, Note, Outcome, PlanProblem, ReadProblem, Side, Table,
};

use crate::args::Mistake;
use crate::closest::closest;

pub const HELP: &str = "\
Compare two CSV files and see how many rows differ.

This is an early development version. It reads CSV files with commas between the values,
saved as UTF-8, and compares the values exactly as they are written.

Usage: compare-my-files FIRST SECOND --key COLUMN

Options:
      --key COLUMN  The column that says which rows belong together, such as an ID.
                    Give it more than once when only several columns together do
  -h, --help        Show this help
  -V, --version     Show the version
      --license     Show the license

A file whose name starts with a hyphen goes after two hyphens: --key ID -- -a.csv b.csv

Exit codes:
  0  no differences
  1  there are differences
  2  the command has to be corrected
  3  a file cannot be read
  4  the result cannot be written
  5  the program itself went wrong
";
pub const SEE_HELP: &str = "Run 'compare-my-files --help' to see what is allowed.";
pub const OUR_MISTAKE: &str = "\
error: the program went wrong, and this is not your fault. There is no result.
Please report it with the lines above: https://github.com/donislawdev/CompareMyFiles/issues";

/// Names of columns shown in one list. A table can have thousands.
const LISTED: usize = 20;
const FILES: [&str; 2] = ["first", "second"];

/// The text with a visible sign in place of every character that would act on the terminal:
/// change its colour, move the cursor or turn the direction of the text.
pub fn visible(text: &str) -> String {
    let sign = |c: char| match c {
        '\0'..='\x1F' => char::from_u32(0x2400 + u32::from(c)).unwrap_or('\u{FFFD}'),
        '\x7F' => '\u{2421}',
        '\u{80}'..='\u{9F}'
        | '\u{200E}'
        | '\u{200F}'
        | '\u{2028}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}' => '\u{FFFD}',
        other => other,
    };
    text.chars().map(sign).collect()
}

fn count(number: u64, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

fn rows(number: u64) -> String {
    count(number, "row", "rows")
}

fn list<'a>(names: impl ExactSizeIterator<Item = &'a str>) -> String {
    let hidden = names.len().saturating_sub(LISTED);
    let shown: Vec<String> = names
        .take(LISTED)
        .map(|n| format!("'{}'", visible(n)))
        .collect();
    let end = if hidden > 0 {
        format!(" and {hidden} more")
    } else {
        String::new()
    };
    shown.join(", ") + &end
}

pub fn mistake(mistake: &Mistake) -> String {
    match mistake {
        Mistake::Unknown { given, meant } => {
            let hint = match meant {
                Some(meant) => format!(" Did you mean '{meant}'?"),
                None if given == "-" => " Reading from standard input is not possible yet.".into(),
                None => String::new(),
            };
            format!("error: unknown argument '{}'.{hint}", visible(given))
        }
        Mistake::NoValue { option } => format!("error: '{option}' needs a value after it."),
        Mistake::NotText { option, given } => {
            format!(
                "error: the value of '{option}' is not valid text: '{}'.",
                visible(given)
            )
        }
        Mistake::NotAlone { option } => {
            format!("error: '{option}' cannot be used together with files or their settings.")
        }
        Mistake::Reserved { word } => format!(
            "error: '{word}' will be a command in a later version. To compare a file with this \
             name, write './{word}'."
        ),
        Mistake::Files { given } => {
            let given = match given {
                0 => "none was given".to_owned(),
                1 => "only one was given".to_owned(),
                more => format!("{more} were given"),
            };
            format!("error: two files are needed, and {given}.")
        }
    }
}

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
        ReadProblem::NotUtf8 { line } => format!(
            "line {line} is not text in UTF-8, the only encoding this version reads. Save the \
             file again as UTF-8, in Excel as 'CSV UTF-8'"
        ),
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
            };
            format!("it is {kind}. This version reads only CSV, so save the table as CSV first")
        }
    };
    format!("error: cannot read '{name}': {reason}.")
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

pub fn result(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) -> String {
    let Outcome { plan, ledger, .. } = outcome;
    let tables = [&comparison.first.table, &comparison.second.table];
    let [first, second] = ledger.files;
    let key = list(
        plan.key
            .iter()
            .map(|pair| tables[0].names()[pair.first].as_str()),
    );
    let compared = plan.compared.len();
    let mut text = format!(
        "{} ({})  {} ({})\nRows matched by: {key}. Columns compared: {compared}.\n\n\
         {} changed   {} the same\n\
         {} only in the first file   {} only in the second file\n",
        names[0],
        rows(first.rows),
        names[1],
        rows(second.rows),
        ledger.changed,
        ledger.same,
        first.alone,
        second.alone,
    );
    for (i, alone) in plan
        .alone
        .iter()
        .enumerate()
        .filter(|(_, alone)| !alone.is_empty())
    {
        let alone = list(
            alone
                .iter()
                .map(|&column| tables[i].names()[column].as_str()),
        );
        line(
            &mut text,
            &format!("Columns only in the {} file: {alone}", FILES[i]),
        );
    }
    if !outcome.differs() {
        line(&mut text, "\nNo differences.");
    }
    let notes = notes(names, comparison, outcome, one_file);
    if !notes.is_empty() {
        line(&mut text, "\nNotes");
        notes
            .iter()
            .for_each(|note| line(&mut text, &format!("  {note}")));
    }
    text
}

fn line(text: &mut String, line: &str) {
    // Writing to a text in memory cannot fail.
    let _ = writeln!(text, "{line}");
}

fn notes(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) -> Vec<String> {
    let mut all = Vec::new();
    if one_file {
        all.push("Both names lead to the same file.".to_owned());
    } else if comparison.identical {
        all.push("The files are identical, byte for byte.".to_owned());
    }
    for (i, file) in [&comparison.first, &comparison.second]
        .into_iter()
        .enumerate()
    {
        let mut add = |note: String| all.push(format!("{}: {note}.", names[i]));
        file.notes.iter().for_each(|n| add(note(n)));
        let without_key = outcome.matches.without_key[i] as u64;
        if without_key > 0 {
            add(format!(
                "{} no value in the key, so nothing in the other file belongs to {}",
                count(without_key, "row has", "rows have"),
                if without_key == 1 { "it" } else { "them" }
            ));
        }
        let repeated = outcome.matches.repeated_keys[i] as u64;
        if repeated > 0 {
            add(format!(
                "{} in more than one row. Identical rows were paired first, the rest in the order \
                 of the file",
                count(repeated, "key is", "keys are")
            ));
        }
    }
    all
}

fn note(note: &Note) -> String {
    match note {
        Note::EmptyRows { count } => {
            format!(
                "{} skipped",
                self::count(*count, "empty row was", "empty rows were")
            )
        }
        Note::UnevenRows {
            shorter,
            longer,
            first,
        } => {
            let shorter = (*shorter > 0)
                .then(|| count(*shorter, "row has fewer values", "rows have fewer values"));
            let longer = (*longer > 0)
                .then(|| count(*longer, "row has more values", "rows have more values"));
            let both: Vec<String> = [shorter, longer].into_iter().flatten().collect();
            format!(
                "{} than the header, starting in line {first}",
                both.join(" and ")
            )
        }
        Note::EmptyColumns { count } => format!(
            "{} skipped",
            self::count(
                *count as u64,
                "column without a name and values was",
                "columns without a name and values were"
            )
        ),
        Note::NamelessColumns { count, first } => format!(
            "{} no name. Such a column is called by its letter, like '{first}'",
            self::count(*count as u64, "column has", "columns have")
        ),
        Note::RepeatedNames { count, first } => format!(
            "{} used by more than one column: '{}'. The next one got a number",
            self::count(*count as u64, "name is", "names are"),
            visible(first)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::OPTIONS;

    #[test]
    fn the_help_describes_every_option_and_nothing_else() {
        let described: Vec<&str> = HELP
            .lines()
            .filter(|line| line.starts_with("  -") || line.starts_with("      --"))
            .filter_map(|line| line.split_whitespace().find(|word| word.starts_with("--")))
            .collect();
        assert_eq!(described, OPTIONS);
    }

    #[test]
    fn data_cannot_act_on_the_terminal() {
        let text = "\x1B[31mred\r\n\u{202E}\u{9B}\x7F \u{105}\u{1F600}";
        assert_eq!(
            visible(text),
            "\u{241B}[31mred\u{240D}\u{240A}\u{FFFD}\u{FFFD}\u{2421} \u{105}\u{1F600}"
        );
    }

    #[test]
    fn a_long_list_says_how_much_is_hidden() {
        let names = vec!["x"; LISTED + 3];
        assert!(list(names.into_iter()).ends_with("'x' and 3 more"));
        assert_eq!(list(["a", "b"].into_iter()), "'a', 'b'");
    }
}
