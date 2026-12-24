//! Every sentence of the command line. The engine gives codes and numbers, and here they
//! become text. It is always English and never depends on the language of the system.

mod causes;
mod command;
mod example;
mod header;
mod lists;
mod near;
mod notes;
mod problems;
mod result;
mod sheet;
mod unclear;
mod unread;
mod why;

pub use lists::items;
pub use notes::notes;
pub use problems::{not_written, unbalanced, wrong_settings};
pub use result::result;
pub use sheet::told_apart;
pub use unread::{changed, not_opened, not_read};

use compare_engine::{ColumnPair, KeyGuess, Table};

use crate::args::{
    DATES, DECIMAL, EMPTY, EXACT, HEADER_ROW, IN_ORDER, ITEMS, KEY, LIST, Mistake, SAME_COLUMN,
    SEPARATOR, SHEET, SIGNS, TOLERANCE,
};

pub const HELP: &str = "\
Compare two Excel or CSV files or two lists, see what differs and why.

This is an early development version. It reads Excel workbooks (XLSX and XLSM), CSV and other
text files with a separator between the values, also one of each kind. The same number or date
written in another way, such as 1,234.50 and 1234.5, is counted apart and is not a difference.

Usage: compare-my-files FIRST SECOND [OPTIONS]

A hyphen in place of a file means standard input: what another program writes, or what you paste.
Two files with one value in each line or row are compared as lists: which items are only in one of them.
Their order, capital letters and spaces around an item do not matter then.

Options:
      --key COLUMN      The column that says which rows belong together, such as an ID.
                        Give it more than once when only several columns together do.
                        Without this option the program chooses a column and says which one
      --in-order        For tables without such a column: match the rows by the order they
                        stand in. A row that was added or removed does not spoil the others
      --same-column NAME NAME
                        One column that has two names: the name in the first file and then
                        the name in the second file
      --ignore-column NAME
                        Leave this column out of the comparison, in both files. Give it more
                        than once for more columns
      --header-row ROW  The number of the line or row with the names of the columns, for a file
                        that has a title or something else above them. Nothing above it is
                        compared. For a file without names of columns give none: its columns
                        are called A, B, C, as in Excel, and its first row is compared too
      --sheet NAME      The sheet of an Excel workbook to compare. Needed only when more than one
                        sheet has values
      --list            Both files are lists: every line is one item, whatever signs are in it.
                        Needed only when the program takes a list for a table
      --items GROUP     For lists: write only the items of one group, one in each line, ready to
                        be pasted: first (only in the first list), second, both or repeated
      --ignore-case     Count capital and small letters as the same: Anna and ANNA
      --ignore-zeros    Count zeros at the start as nothing: 007 and 7
      --tolerance NUMBER
                        Count numbers as the same when they are no further apart than this,
                        such as 0.01
      --empty WORD      A word that means an empty cell in these files, such as NULL. Give it
                        more than once for more words
      --exact           Compare the values letter by letter, so that 1.50 and 1.5 are different
      --decimal SIGN    What stands before the fraction of a number: point (1,234.50) or
                        comma (1.234,50). Needed only when the program asks for it
      --dates ORDER     What comes first in a date like 03/04/2026: day-first or month-first.
                        Needed only when the program asks for it
      --separator SIGN  What stands between the values: comma, semicolon, tab, pipe, space
                        or another sign. Without this option the program finds it out
      --encoding NAME   How the letters are saved, such as utf-8, windows-1250 or utf-16le.
                        Without this option the program finds it out, and the result says
                        when it had to guess
  -h, --help            Show this help
  -V, --version         Show the version
      --license         Show the license

--header-row, --sheet, --decimal, --dates, --separator and --encoding can be for only one of the
files: --sheet first=May --sheet second=June --header-row first=4
--ignore-case and --ignore-zeros are for every column, the key too. --tolerance and --empty are
for the values that are compared, and not for the key or for lists. None of them goes together
with --exact.
A file whose name starts with a hyphen goes after two hyphens: --key ID -- -a.csv b.csv

Exit codes:
  0    no differences, or only in the way the same values are written
  1    there are differences
  2    the command has to be corrected
  3    a file cannot be read
  4    the result cannot be written
  5    the program itself went wrong
  130  stopped with Ctrl+C
";
/// For somebody who sees nothing happen.
pub const TYPE_THE_LIST: &str = "\
Type or paste the text here. Then press Enter and Ctrl+D, or on Windows Ctrl+Z and Enter.";
pub const NOT_LISTS: &str = "\
error: '--items' is for lists, and these files are tables. If every line of them is one item, add \
--list too.";
pub const SEE_HELP: &str = "Run 'compare-my-files --help' to see what is allowed.";
pub const OUR_MISTAKE: &str = "\
error: the program went wrong, and this is not your fault. There is no result.
Please report it with the lines above: https://github.com/donislawdev/CompareMyFiles/issues";

/// Names of columns shown in one list. A table can have thousands.
const LISTED: usize = 20;
/// What the options call the two files.
const FILES: [&str; 2] = ["first", "second"];

/// The text with a visible sign in place of every character that would act on the terminal:
/// change its colour, move the cursor or turn the direction of the text.
pub fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '\0'..='\x1F' => shown.extend(char::from_u32(0x2400 + u32::from(sign))),
            '\x7F' => shown.push('\u{2421}'),
            '\u{80}'..='\u{9F}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}' => shown += &as_number(sign),
            other => shown.push(other),
        }
    }
    shown
}

/// A character that cannot be seen or told from another one, such as `<U+00A0>`.
fn as_number(sign: char) -> String {
    format!("<U+{:04X}>", u32::from(sign))
}

fn count(number: u64, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

/// What this column is called in each file.
fn names_of(tables: [&Table; 2], pair: ColumnPair) -> [&str; 2] {
    let [first, second] = tables.map(Table::names);
    [&first[pair.first], &second[pair.second]]
}

/// What the places of a file are counted in: a text has lines, and a sheet has rows.
fn line_word(table: &Table) -> &'static str {
    if table.is_sheet() { "row" } else { "line" }
}

fn rows(number: u64) -> String {
    count(number, "row", "rows")
}

/// `4 of 20 rows`. In a long file only a part of the rows is looked at, and that has to be said.
fn partnered(guess: KeyGuess, tables: [&Table; 2]) -> String {
    let all = tables.iter().any(|table| table.rows() == guess.looked_at);
    let looked_at = if all { "" } else { " looked at" };
    let of = rows(guess.looked_at as u64);
    format!("{} of {of}{looked_at}", guess.partnered)
}

/// The separator as a person calls it, in the word that `--separator` takes.
fn sign(separator: u8) -> String {
    let named = SIGNS.iter().find(|(_, sign)| *sign == separator);
    named.map_or_else(
        || format!("'{}'", char::from(separator)),
        |(name, _)| (*name).to_owned(),
    )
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

/// What can stand after an option.
fn allowed_values(option: &str) -> &'static str {
    match option {
        SEPARATOR => {
            "Give comma, semicolon, tab, pipe, space or one sign that is not a letter, a digit or \
             a quotation mark"
        }
        DECIMAL => "Give point or comma",
        DATES => "Give day-first or month-first",
        TOLERANCE => {
            "Give a number that is not negative, with a point before the fraction, such as 0.01"
        }
        HEADER_ROW => {
            "Give the number of the line or row with the names of the columns, such as 4, or none for a \
             file without them"
        }
        SHEET => "Give the name of a sheet, as it stands on its tab",
        ITEMS => "Give first, second, both or repeated",
        EMPTY => {
            "A cell with nothing in it is known to be empty. Give a word that means the same, such \
             as NULL"
        }
        _ => "Give a name such as utf-8, utf-16le, windows-1250, windows-1252 or iso-8859-2",
    }
}

/// Options that change nothing, because they are for another kind of file.
pub fn useless(names: &[String; 2], options: &[(&str, usize)]) -> String {
    let one = |&(option, file): &(&str, usize)| {
        let name = &names[file];
        if option == SHEET {
            format!("error: '{option}' is for workbooks, and '{name}' has no sheets. Leave it out.")
        } else {
            format!(
                "error: '{option}' is for text files, such as CSV, and '{name}' is a workbook. Leave \
                 it out."
            )
        }
    };
    let mut all: Vec<String> = options.iter().map(one).collect();
    // The same file can be given twice.
    all.dedup();
    all.join("\n")
}

pub fn mistake(mistake: &Mistake) -> String {
    match mistake {
        Mistake::Unknown { given, meant } => {
            let hint = match meant {
                Some(meant) => format!(" Did you mean '{meant}'?"),
                None => String::new(),
            };
            format!("error: unknown argument '{}'.{hint}", visible(given))
        }
        Mistake::NoValue { option } => {
            // A terminal takes ; and | for itself, and then they never get here.
            let hint = if *option == SEPARATOR {
                " Write the sign as a word, such as semicolon, or in quotation marks."
            } else {
                ""
            };
            format!("error: '{option}' needs a value after it.{hint}")
        }
        Mistake::NotTwoNames => format!(
            "error: '{SAME_COLUMN}' needs two names after it: the name of the column in the first \
             file and its name in the second file. For example: {SAME_COLUMN} Price Cost"
        ),
        Mistake::WrongValue { option, given } => format!(
            "error: '{}' is not a value for '{option}'. {}.",
            visible(given),
            allowed_values(option)
        ),
        Mistake::Twice { option } if *option == TOLERANCE => {
            format!("error: '{option}' was given twice. Give it once, for all columns.")
        }
        Mistake::Twice { option } if *option == ITEMS => {
            format!("error: '{option}' was given twice. Give it once, with one group.")
        }
        Mistake::Twice { option } => format!(
            "error: '{option}' was given twice for the same file. For different files, write \
             {option} first=... {option} second=..."
        ),
        Mistake::NotWithExact { option } => format!(
            "error: '{option}' cannot be used together with '{EXACT}', which compares all values \
             letter by letter."
        ),
        Mistake::KeyAndOrder => format!(
            "error: '{KEY}' and '{IN_ORDER}' cannot be used together. Rows are matched either by \
             a key, wherever they stand, or by their order."
        ),
        Mistake::NotWithList { option } if *option == IN_ORDER => format!(
            "error: '{option}' cannot be used together with '{LIST}'. The order of the items in a \
             list does not matter: the result says which of them are only in one list."
        ),
        Mistake::NotWithList { option } => format!(
            "error: '{option}' cannot be used together with '{LIST}'. In a list every line or row is one \
             item, so there are no columns."
        ),
        Mistake::OneInput => "error: only one of the two files can be '-'. Standard input can be \
                              read only once."
            .to_owned(),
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
            "\u{241B}[31mred\u{240D}\u{240A}<U+202E><U+009B>\u{2421} \u{105}\u{1F600}"
        );
    }

    #[test]
    fn a_long_list_says_how_much_is_hidden() {
        let names = vec!["x"; LISTED + 3];
        assert!(list(names.into_iter()).ends_with("'x' and 3 more"));
        assert_eq!(list(["a", "b"].into_iter()), "'a', 'b'");
    }
}
