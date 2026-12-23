//! Characters that look alike, look like nothing, or stand for one plain character.

/// Characters nobody sees. The one that joins two emoji into another picture is not here, because
/// without it the text looks different.
pub const fn is_invisible(sign: char) -> bool {
    matches!(sign,
        '\0'..='\x08' | '\x0E'..='\x1F' | '\x7F'..='\u{84}' | '\u{86}'..='\u{9F}'
        | '\u{AD}' | '\u{34F}' | '\u{180E}' | '\u{200B}' | '\u{200C}' | '\u{200E}' | '\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}')
}

pub const fn is_line_break(sign: char) -> bool {
    matches!(sign, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// Every space but the usual one, such as one that does not break the line, or a tab.
pub fn is_special_space(sign: char) -> bool {
    sign != ' ' && sign.is_whitespace() && !is_line_break(sign)
}

/// Whether a person cannot tell this character from a usual space or from nothing, or sees it
/// only as a part of the letter before it.
#[must_use]
pub fn is_hidden(sign: char) -> bool {
    is_invisible(sign) || is_special_space(sign) || matches!(sign, '\u{300}'..='\u{36F}')
}

/// The text without the spaces and the characters nobody sees at its ends.
pub fn visible(text: &str) -> &str {
    let is_plain = |byte: Option<&u8>| byte.is_none_or(u8::is_ascii_graphic);
    let bytes = text.as_bytes();
    if is_plain(bytes.first()) && is_plain(bytes.last()) {
        // So do almost all texts begin and end.
        return text;
    }
    text.trim_matches(|sign: char| sign.is_whitespace() || is_invisible(sign))
}

/// The sign on the keyboard for a quotation mark, an apostrophe or a dash that a text editor
/// puts in its place.
pub const fn plain(sign: char) -> char {
    match sign {
        '\u{2018}'..='\u{201B}' | '\u{2039}' | '\u{203A}' | '\u{2032}' | '\u{B4}' => '\'',
        '\u{201C}'..='\u{201F}' | '\u{AB}' | '\u{BB}' | '\u{2033}' => '"',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        other => other,
    }
}

/// Cyrillic and Greek letters, and the Latin ones that look the same.
const LOOKALIKES: [(char, char); 57] = [
    ('\u{391}', 'A'),
    ('\u{392}', 'B'),
    ('\u{395}', 'E'),
    ('\u{396}', 'Z'),
    ('\u{397}', 'H'),
    ('\u{399}', 'I'),
    ('\u{39A}', 'K'),
    ('\u{39C}', 'M'),
    ('\u{39D}', 'N'),
    ('\u{39F}', 'O'),
    ('\u{3A1}', 'P'),
    ('\u{3A4}', 'T'),
    ('\u{3A5}', 'Y'),
    ('\u{3A7}', 'X'),
    ('\u{3BD}', 'v'),
    ('\u{3BF}', 'o'),
    ('\u{3F3}', 'j'),
    ('\u{401}', '\u{CB}'),
    ('\u{405}', 'S'),
    ('\u{406}', 'I'),
    ('\u{407}', '\u{CF}'),
    ('\u{408}', 'J'),
    ('\u{410}', 'A'),
    ('\u{412}', 'B'),
    ('\u{415}', 'E'),
    ('\u{41A}', 'K'),
    ('\u{41C}', 'M'),
    ('\u{41D}', 'H'),
    ('\u{41E}', 'O'),
    ('\u{420}', 'P'),
    ('\u{421}', 'C'),
    ('\u{422}', 'T'),
    ('\u{423}', 'Y'),
    ('\u{425}', 'X'),
    ('\u{430}', 'a'),
    ('\u{435}', 'e'),
    ('\u{43E}', 'o'),
    ('\u{440}', 'p'),
    ('\u{441}', 'c'),
    ('\u{443}', 'y'),
    ('\u{445}', 'x'),
    ('\u{451}', '\u{EB}'),
    ('\u{455}', 's'),
    ('\u{456}', 'i'),
    ('\u{457}', '\u{EF}'),
    ('\u{458}', 'j'),
    ('\u{475}', 'v'),
    ('\u{4AE}', 'Y'),
    ('\u{4BB}', 'h'),
    ('\u{4C0}', 'I'),
    ('\u{4CF}', 'l'),
    ('\u{501}', 'd'),
    ('\u{50C}', 'G'),
    ('\u{51A}', 'Q'),
    ('\u{51B}', 'q'),
    ('\u{51C}', 'W'),
    ('\u{51D}', 'w'),
];

/// The Latin letter that looks like this Cyrillic or Greek one.
pub fn latin(sign: char) -> char {
    if !matches!(sign, '\u{370}'..='\u{52F}') {
        return sign;
    }
    let found = LOOKALIKES.iter().find(|(letter, _)| *letter == sign);
    found.map_or(sign, |(_, latin)| *latin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use unicode_security::confusable_detection::skeleton;

    #[test]
    fn letters_that_look_alike_are_the_ones_unicode_lists() {
        for (letter, latin) in LOOKALIKES {
            let [one, other] =
                [letter, latin].map(|c| skeleton(c.encode_utf8(&mut [0; 4])).collect::<String>());
            assert_eq!(one, other, "{letter} {latin}");
        }
        assert_eq!(latin('\u{416}'), '\u{416}');
    }

    #[test]
    fn only_the_ends_are_cut() {
        for (text, cut) in [
            ("", ""),
            (" \t\u{A0}\u{FEFF}", ""),
            ("a b", "a b"),
            ("\u{FEFF} a\u{200B}b \n", "a\u{200B}b"),
            ("\u{142}", "\u{142}"),
            ("a\u{A0}", "a"),
        ] {
            assert_eq!(visible(text), cut, "{text:?}");
        }
    }

    #[test]
    fn every_sign_is_of_one_kind() {
        for sign in '\0'..=char::MAX {
            let kinds = [
                is_invisible(sign),
                is_line_break(sign),
                is_special_space(sign),
                plain(sign) != sign,
                latin(sign) != sign,
                sign == ' ',
            ];
            assert!(kinds.iter().filter(|&&is| is).count() <= 1, "{sign:?}");
        }
    }
}
