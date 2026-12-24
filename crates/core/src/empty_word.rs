//! Cells that hold nothing, or a word that says so.

use crate::letters::visible;
use crate::value::NO_DATE;

/// Words that programs and people write into a cell that has no value.
const EMPTY_WORDS: [&str; 24] = [
    "null",
    "(null)",
    "<null>",
    "\\N",
    "none",
    "nil",
    "nan",
    "na",
    "n/a",
    "#n/a",
    "<na>",
    "n.a.",
    "n/d",
    "#n/d",
    "#n/d!",
    "b/d",
    "brak",
    "undefined",
    "(blank)",
    "-",
    "--",
    "---",
    "\u{2013}",
    "\u{2014}",
];

/// Nothing a person can see.
pub fn is_blank(text: &str) -> bool {
    visible(text).is_empty()
}

pub fn is_empty_word(text: &str) -> bool {
    let text = text.trim();
    let is_word = |word: &&str| word.eq_ignore_ascii_case(text);
    EMPTY_WORDS.iter().any(is_word) || text.starts_with(NO_DATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_for_an_empty_cell_is_known_however_it_is_written() {
        for text in [
            "NULL",
            " null ",
            "N/A",
            "#N/A",
            "-",
            "\u{2014}",
            "0000-00-00 00:00:00",
        ] {
            assert!(is_empty_word(text) && !is_blank(text), "{text}");
        }
        for text in ["", "0", "nulls", "Nan Goldin", "no", "2000-00-00"] {
            assert!(!is_empty_word(text), "{text}");
        }
        assert!(is_blank("") && is_blank(" \t\u{A0}\u{FEFF}"));
    }
}
