//! Options with names of columns in them, ready to be copied into a terminal.

use std::fmt::Write;

use super::visible;
use crate::args::{KEY, SAME_COLUMN};

/// Signs that mean only themselves between double quotation marks, in every common terminal.
const SAFE: &str = " _-.,:;/()[]+#&=@*'";

pub fn key(column: &str) -> String {
    option(KEY, &[column])
}

pub fn same_column(first: &str, second: &str) -> String {
    option(SAME_COLUMN, &[first, second])
}

/// `--key "Product code"`. A file from somebody else can have a column called `$(...)`, and a
/// terminal would run what is inside. Such a name is never put into something to copy.
fn option(option: &str, names: &[&str]) -> String {
    let mut text = option.to_owned();
    if !names.iter().all(|name| can_be_copied(name)) {
        let one = if names.len() == 1 {
            "with this name"
        } else {
            "with these two names"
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
