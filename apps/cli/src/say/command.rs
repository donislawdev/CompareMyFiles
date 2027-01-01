//! Options with names and words from the files in them, ready to be copied into a terminal.

use std::fmt::Write;

use compare_engine::Distance;

use super::{FILES, visible};
use crate::args::{EMPTY, KEY, SAME_COLUMN, SHEET, TOLERANCE};

/// Signs that mean only themselves between double quotation marks, in every common terminal.
const SAFE: &str = " _-.,:;/()[]+#&=@*'";

pub fn key(column: &str) -> String {
    option(KEY, &[column])
}

/// `--sheet "first=May"`. Another file often has sheets with other names.
pub fn sheet(file: usize, name: &str) -> String {
    option(SHEET, &[&format!("{}={name}", FILES[file])])
}

pub fn same_column(first: &str, second: &str) -> String {
    option(SAME_COLUMN, &[first, second])
}

/// `--same-column A Id --same-column B Name`. Nothing when one of the names cannot be copied.
pub fn same_columns<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Option<String> {
    let one = |(first, second)| {
        let is_safe = can_be_copied(first) && can_be_copied(second);
        is_safe.then(|| same_column(first, second))
    };
    let all: Option<Vec<String>> = pairs.map(one).collect();
    Some(all?.join(" "))
}

pub fn tolerance(distance: Distance) -> String {
    format!("{TOLERANCE} {distance}")
}

/// `--empty NULL --empty="-"`. After the sign of equality a word can begin with a hyphen.
pub fn empty_words<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let all = words.map(|word| match word.strip_prefix('-') {
        Some(rest) if can_be_copied(rest.trim_start_matches('-')) => format!("{EMPTY}=\"{word}\""),
        _ => option(EMPTY, &[word]),
    });
    all.collect::<Vec<_>>().join(" ")
}

/// `--key "Product code"`. A file from somebody else can have a column called `$(...)`, and a
/// terminal would run what is inside. Such a name is never put into something to copy.
fn option(option: &str, names: &[&str]) -> String {
    let mut text = option.to_owned();
    if !names.iter().all(|name| can_be_copied(name)) {
        let one = match names {
            [_] if option == EMPTY => "with this word",
            [_] => "with this name",
            _ => "with these two names",
        };
        return format!("{text} {one}, written the way your terminal wants it");
    }
    for name in names {
        let is_plain = !name.is_empty() && name.chars().all(char::is_alphanumeric);
        let mark = if is_plain { "" } else { "\"" };
        write!(text, " {mark}{name}{mark}").expect("text in memory");
    }
    text
}

fn can_be_copied(name: &str) -> bool {
    let is_safe = |c: char| c.is_alphanumeric() || SAFE.contains(c);
    // A name like `--key` would be taken for an option.
    name.chars().all(is_safe) && !name.starts_with('-') && visible(name) == name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_ready_for_a_terminal() {
        assert_eq!(key("Id"), "--key Id");
        assert_eq!(key("Kod_1"), "--key \"Kod_1\"");
        assert_eq!(
            same_column("Price, net", "\u{142}\u{F3}d\u{17C}"),
            "--same-column \"Price, net\" \u{142}\u{F3}d\u{17C}"
        );
    }

    #[test]
    fn a_word_for_an_empty_cell_can_begin_with_a_hyphen() {
        let said = empty_words(["NULL", "n/a", "-", "--"].into_iter());
        let expected = r#"--empty NULL --empty "n/a" --empty="-" --empty="--""#;
        assert_eq!(said, expected);
        let said = empty_words(["-$(calc)"].into_iter());
        assert!(!said.contains("calc"), "{said}");
    }

    #[test]
    fn a_name_that_a_terminal_would_run_is_not_offered() {
        for name in [
            "$(calc)",
            "`calc`",
            "a\" & calc \"",
            "%PATH%",
            "!!",
            "a\\",
            "a\u{201D}; calc",
            "a\nb",
            "--key",
            "\u{202E}x",
        ] {
            let said = key(name);
            assert!(said.starts_with("--key with this name"), "{said}");
            assert!(!same_column("Id", name).contains(name), "{name}");
        }
    }
}
