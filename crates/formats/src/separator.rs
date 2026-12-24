//! What stands between the values of a file.

use compare_core::ReadProblem;

use crate::csv::CsvReader;

pub const COMMON: [u8; 4] = *b",;\t|";

/// Whether a sign can stand between values. A letter or a digit would be a slip of the hand,
/// and a quotation mark and a line end have their own meaning.
#[must_use]
pub const fn can_separate(sign: u8) -> bool {
    sign == b'\t' || sign == b' ' || (sign.is_ascii_punctuation() && sign != b'"')
}

/// The separator from a first line like `sep=;`. Excel reads it as a setting.
pub fn setting(text: &str) -> Option<u8> {
    let line = text.split(['\n', '\r']).next()?;
    let (name, value) = line.split_at_checked(4)?;
    match value.as_bytes() {
        &[sign] if name.eq_ignore_ascii_case("sep=") && can_separate(sign) => Some(sign),
        _ => None,
    }
}

/// The sign that splits the text below the skipped lines into rows as wide as the first one.
/// `None` when none does, so every row is one value.
///
/// # Errors
/// `UnclearSeparator` when two signs do. In `Price, net;Pieces` over `1,50;3` a person sees
/// the right one, and a program can only guess.
pub fn recognise(text: &str, skipped: u32) -> Result<Option<u8>, ReadProblem> {
    let read = COMMON.map(|sign| (sign, CsvReader::sample(text, sign, skipped)));
    let has_rows = |(_, sample): &(u8, Option<CsvReader>)| {
        sample.as_ref().is_some_and(|sample| sample.rows() > 0)
    };
    if skipped > 0 && !read.iter().any(has_rows) {
        // The header is somewhere below this text, so the lines above it have to tell.
        return recognise(text, 0);
    }
    let mut fitting = read.iter().filter(|(_, sample)| {
        // At least half of the rows have to agree, because some files have uneven rows.
        let fits = |s: &CsvReader| s.width() >= 2 && s.uneven_rows() * 2 <= s.rows();
        sample.as_ref().is_some_and(fits)
    });
    match (fitting.next(), fitting.next()) {
        (Some(&(first, _)), Some(&(second, _))) => {
            Err(ReadProblem::UnclearSeparator { first, second })
        }
        (Some((sign, _)), None) => Ok(Some(*sign)),
        // An empty sheet is saved as rows like `;;`, which are no values for the right sign.
        _ => {
            let is_empty = |s: &CsvReader| s.rows() == 0;
            let sign = read.iter().find(|(_, s)| s.as_ref().is_some_and(is_empty));
            Ok(sign.map(|(sign, _)| *sign))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_that_makes_even_rows_wins() {
        for (text, expected) in [
            ("a,b\n1,2\n", Some(b',')),
            ("Price;Pieces\n1,50;3\n2,75;4\n", Some(b';')),
            ("a\tb\n1,5\t2;3\n", Some(b'\t')),
            ("a|b\n1|2\n", Some(b'|')),
            // Two of three rows are uneven, and still nothing else splits the header.
            ("a,b\n1\n1,2\n1,2,3\n1,2\n", Some(b',')),
            ("a;b\n\"x\n,y\";2\n", Some(b';')),
            ("Name\nSmith, John\nBrown, Ann\n", None),
            ("Last, first\nSmith\nBrown\nWhite\n", None),
            ("one\ntwo\n", None),
            (";;\n;;\n", Some(b';')),
        ] {
            assert_eq!(recognise(text, 0), Ok(expected), "{text:?}");
        }
    }

    #[test]
    fn lines_above_the_header_do_not_decide() {
        let text = "Sales, May\nOslo, Rome\n\nId;Price\n1;5,50\n2;6,00\n";
        assert_eq!(recognise(text, 0), Ok(Some(b',')));
        assert_eq!(recognise(text, 3), Ok(Some(b';')));
        // Nothing is seen of the table yet.
        assert_eq!(recognise(text, 99), recognise(text, 0));
    }

    #[test]
    fn two_signs_that_fit_are_a_question() {
        for text in ["Price, net;Pieces\n1,50;3\n", "a;b,c"] {
            let (first, second) = (b',', b';');
            let unclear = ReadProblem::UnclearSeparator { first, second };
            assert_eq!(recognise(text, 0), Err(unclear), "{text:?}");
        }
    }

    #[test]
    fn the_setting_for_excel_is_read() {
        assert_eq!(setting("sep=;\r\na;b"), Some(b';'));
        assert_eq!(setting("SEP=\t\ra"), Some(b'\t'));
        for text in [
            "sep=",
            "sep=;;",
            "sep=x",
            "sep=\"",
            "sepa;b",
            "",
            "\u{105}\u{105}\u{105}",
        ] {
            assert_eq!(setting(text), None, "{text:?}");
        }
    }
}
