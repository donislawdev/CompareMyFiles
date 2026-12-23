//! Two values that differ, short enough for one line and with the difference in sight.

use compare_engine::is_hidden;

use super::{as_number, visible};

/// Characters shown of a long value, and how many of them stand before the difference.
const SHOWN: usize = 50;
const BEFORE: usize = 20;

/// `such as 'a' and 'b'`. With `marks` a character that looks like another one, or like nothing,
/// is shown as its number in Unicode, such as `<U+00A0>`.
pub fn such_as(first: &str, second: &str, marks: bool) -> String {
    let same = first
        .chars()
        .zip(second.chars())
        .take_while(|(a, b)| a == b);
    let same = same.count();
    let shown = |text| shorten(text, same, marks);
    if first == second {
        return format!("such as '{}'", shown(first));
    }
    format!("such as '{}' and '{}'", shown(first), shown(second))
}

/// The part of a text around the place from which it differs.
pub fn shorten(text: &str, differs_at: usize, marks: bool) -> String {
    let is_long = text.chars().nth(SHOWN).is_some();
    let start = if is_long {
        differs_at.saturating_sub(BEFORE)
    } else {
        0
    };
    let mut rest = text.chars().enumerate().skip(start);
    let mut shown = String::new();
    for (place, sign) in rest.by_ref().take(SHOWN) {
        let is_the_difference = place == differs_at && !sign.is_ascii();
        if marks && (is_hidden(sign) || is_the_difference) {
            shown += &as_number(sign);
        } else {
            shown += &visible(sign.encode_utf8(&mut [0; 4]));
        }
    }
    let before = if start > 0 { "..." } else { "" };
    let after = if rest.next().is_some() { "..." } else { "" };
    format!("{before}{shown}{after}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_value_is_shown_around_the_difference() {
        let long = |sign: &str| format!("{}{sign}{}", "a".repeat(90), "b".repeat(90));
        let said = such_as(&long("1"), &long("2"), false);
        let part = |sign: &str| format!("'...{}{sign}{}...'", "a".repeat(20), "b".repeat(29));
        assert_eq!(said, format!("such as {} and {}", part("1"), part("2")));
        // One that is much shorter is still shown whole.
        let said = such_as("aaa", &"a".repeat(60), false);
        assert_eq!(said, format!("such as 'aaa' and '{}...'", "a".repeat(50)));
    }

    #[test]
    fn what_nobody_sees_is_shown_as_a_number() {
        let said = such_as("a b", "a\u{A0}b\u{200B}", true);
        assert_eq!(said, "such as 'a b' and 'a<U+00A0>b<U+200B>'");
        let said = such_as("Kod\u{44F}", "K\u{43E}d\u{44F}", true);
        assert_eq!(said, "such as 'Kod\u{44F}' and 'K<U+043E>d\u{44F}'");
        assert_eq!(
            such_as("5", "\u{20AC}", false),
            "such as '5' and '\u{20AC}'"
        );
        assert_eq!(such_as("x\x1B", "x\x1B", false), "such as 'x\u{241B}'");
        let said = such_as("n", "\u{C5}\u{84}", false);
        assert_eq!(said, "such as 'n' and '\u{C5}<U+0084>'");
    }
}
