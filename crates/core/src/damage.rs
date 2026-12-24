//! Letters saved in one encoding and read in another: a letter with an accent that became two
//! strange ones.

use alloc::vec::Vec;

use encoding_rs::{Encoding, IBM866, ISO_8859_2, KOI8_R, MACINTOSH, WINDOWS_1250, WINDOWS_1251};
use encoding_rs::{WINDOWS_1252, WINDOWS_1253, WINDOWS_1254, WINDOWS_1257};
use foldhash::fast::FixedState;
use hashbrown::HashSet;

/// Encodings that have one byte for each letter. The first 128 are the same in all of them. A web
/// browser takes Latin-1 for the first one, but other programs do not, so `new` adds it.
const ENCODINGS: [&Encoding; 10] = [
    WINDOWS_1252,
    WINDOWS_1250,
    ISO_8859_2,
    WINDOWS_1251,
    MACINTOSH,
    IBM866,
    KOI8_R,
    WINDOWS_1253,
    WINDOWS_1254,
    WINDOWS_1257,
];
const FIRST_LETTER: u8 = 0x80;
/// Stands where a letter could not be read.
const LOST: char = '\u{FFFD}';
/// Several encodings are for Cyrillic, so one letter that looks swapped can be a real change.
const ENOUGH_CYRILLIC: usize = 3;

pub struct Damage {
    /// What each encoding has from byte 128 on.
    tables: Vec<Vec<char>>,
    /// A letter, and what another encoding has in its place. It gives a quick no, because most
    /// texts are not damaged.
    swapped: HashSet<(char, char), FixedState>,
}

impl Damage {
    pub fn new() -> Self {
        let bytes: Vec<u8> = (FIRST_LETTER..=u8::MAX).collect();
        let table = |encoding: &&'static Encoding| {
            let (text, _) = encoding.decode_without_bom_handling(&bytes);
            text.chars().collect::<Vec<char>>()
        };
        let mut tables: Vec<Vec<char>> = ENCODINGS.iter().map(table).collect();
        // Latin-1 has every letter at the place it has in Unicode.
        tables.push(bytes.iter().copied().map(char::from).collect());
        let mut swapped = HashSet::default();
        for saved in &tables {
            for read in tables.iter().filter(|read| *read != saved) {
                let letters = saved.iter().copied().zip(read.iter().copied());
                swapped.extend(letters.filter(|(letter, _)| *letter != LOST));
            }
        }
        Self { tables, swapped }
    }

    /// Whether the second text is the first one, saved or read in the wrong encoding.
    pub fn is_damaged(&self, text: &str, damaged: &str) -> bool {
        // Damage never touches a letter that every encoding has.
        let same = text.bytes().zip(damaged.bytes());
        let same = same.take_while(|(a, b)| a == b && a.is_ascii()).count();
        let (text, damaged) = (&text[same..], &damaged[same..]);
        let is_lost = |(a, b): (char, char)| a == b || !a.is_ascii() && matches!(b, '?' | LOST);
        if is_every(text, damaged, is_lost) {
            return text != damaged;
        }
        if text.is_empty() || text.starts_with(|letter: char| letter.is_ascii()) {
            return false;
        }
        // One letter became two or three of them, so only a longer text can come from it.
        let is_longer = damaged.len() > text.len();
        let is_read = |table: &Vec<char>| is_read_as(table, text, damaged);
        is_longer && self.tables.iter().any(is_read) || self.is_swapped(text, damaged)
    }

    fn is_swapped(&self, text: &str, damaged: &str) -> bool {
        let can_be_swapped = |(letter, other): (char, char)| {
            letter.is_ascii() && letter == other || self.swapped.contains(&(letter, other))
        };
        if !is_every(text, damaged, can_be_swapped) {
            return false;
        }
        let is_cyrillic = |sign: char| matches!(sign, '\u{400}'..='\u{4FF}');
        let other = text.chars().zip(damaged.chars()).filter(|(a, b)| a != b);
        let mut cyrillic = other.map(|(a, b)| is_cyrillic(a) && is_cyrillic(b));
        if cyrillic.clone().count() < ENOUGH_CYRILLIC && cyrillic.all(|both| both) {
            return false;
        }
        let pairs = self.tables.iter().flat_map(|saved| {
            let reads = self.tables.iter();
            reads.map(move |read| (saved, read))
        });
        let mut found = pairs.map(|(saved, read)| {
            is_every(text, damaged, |(letter, other)| {
                let mut places = saved.iter().zip(read);
                let is_place = |(&one, &two): (&char, &char)| (one, two) == (letter, other);
                letter.is_ascii() || places.any(is_place)
            })
        });
        found.any(|is_damaged| is_damaged)
    }
}

/// Whether two texts are as long and this is true for every pair of their characters.
fn is_every(text: &str, damaged: &str, is_true: impl Fn((char, char)) -> bool) -> bool {
    let mut others = damaged.chars();
    text.chars()
        .all(|sign| others.next().is_some_and(|other| is_true((sign, other))))
        && others.next().is_none()
}

/// Whether a text saved as UTF-8 looks like this when it is read with one byte for each letter.
fn is_read_as(table: &[char], text: &str, damaged: &str) -> bool {
    let read = |byte: u8| {
        let place = byte.checked_sub(FIRST_LETTER).map(usize::from);
        place.map_or(char::from(byte), |place| table[place])
    };
    text.bytes().map(read).eq(damaged.chars())
}

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use super::*;

    /// Words with accents in Polish, Czech, Russian, German and Greek.
    const TEXTS: [&str; 5] = [
        "Za\u{17C}\u{F3}\u{142}\u{107} g\u{119}\u{15B}l\u{105} ja\u{17A}\u{144}",
        "P\u{159}\u{ED}li\u{161} \u{17E}lu\u{165}ou\u{10D}k\u{FD} k\u{16F}\u{148}",
        "\u{421}\u{44A}\u{435}\u{448}\u{44C} \u{435}\u{449}\u{451}",
        "Gr\u{F6}\u{DF}e",
        "\u{395}\u{3BB}\u{3BB}\u{3B7}\u{3BD}\u{3B9}\u{3BA}\u{3AC}",
    ];

    /// Every way to save a text in one encoding and to read it in another.
    #[test]
    fn every_mix_of_two_encodings_is_recognised() {
        let damage = Damage::new();
        let read = |bytes: &[u8], table: &[char]| -> String {
            let place = |byte: u8| byte.checked_sub(FIRST_LETTER).map(usize::from);
            let sign = |byte: u8| place(byte).map_or(char::from(byte), |place| table[place]);
            bytes.iter().map(|byte| sign(*byte)).collect()
        };
        let mut mixed = 0;
        for text in TEXTS {
            for table in &damage.tables {
                let damaged = read(text.as_bytes(), table);
                assert!(damage.is_damaged(text, &damaged), "{text} {damaged}");
                assert!(!damage.is_damaged(text, text));
            }
            for (i, saved) in ENCODINGS.into_iter().enumerate() {
                let (bytes, _, is_lost) = saved.encode(text);
                if is_lost {
                    continue;
                }
                for table in damage.tables.iter().skip(i + 1).chain(&damage.tables[..i]) {
                    let damaged = read(&bytes, table);
                    let is_other = damaged != text;
                    assert_eq!(
                        damage.is_damaged(text, &damaged),
                        is_other,
                        "{text} {damaged}"
                    );
                    mixed += usize::from(is_other);
                }
            }
        }
        assert!(mixed > 50, "{mixed}");
    }

    #[test]
    fn another_word_is_not_called_damaged() {
        let damage = Damage::new();
        for (text, other) in [
            // One letter of a Russian word: the two have one place in two encodings.
            (
                "\u{43A}\u{43E}\u{442}\u{430}",
                "\u{43A}\u{43E}\u{442}\u{440}",
            ),
            ("\u{430}", "\u{440}"),
            ("\u{141}ukasz", "\u{141}ucja"),
            ("\u{142}ad", "\u{142}ada"),
            ("\u{142}a?", "\u{142}b?"),
            ("a?", "a"),
            ("", "?"),
            ("\u{E9}", "\u{C3}"),
        ] {
            assert!(!damage.is_damaged(text, other), "{text} {other}");
            assert!(!damage.is_damaged(other, text), "{other} {text}");
        }
        assert!(damage.is_damaged("Gda\u{144}sk", "Gda\u{F1}sk"));
        // UTF-8 read as Latin-1, where the second byte is a character nobody sees.
        assert!(damage.is_damaged("Gda\u{144}sk", "Gda\u{C5}\u{84}sk"));
        assert!(damage.is_damaged("\u{17B}\u{F3}\u{142}w", "\u{17B}\u{F3}?w"));
    }
}
