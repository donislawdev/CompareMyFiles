//! Two texts compared as if some of their differences were not there.

use core::hash::{Hash, Hasher};
use core::iter;
use core::str::Chars;

use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};

use crate::letters::{is_invisible, is_line_break, is_special_space, latin, plain};
use crate::reason::{Reason, ReasonSet, Reasons};

/// Explains the difference between two texts with some of these reasons, or not at all. They are
/// never the same text.
pub fn explain(first: &str, second: &str, allowed: ReasonSet) -> Option<Reasons> {
    let [first, second] = where_they_part(first, second)?;
    let trimmed = [first, second].map(str::trim);
    if trimmed[0] == trimmed[1] && allowed.has(Reason::EdgeSpace) {
        // The most common reason: a program that fills its columns up with spaces.
        let shown = [
            first.len() > trimmed[0].len(),
            second.len() > trimmed[1].len(),
        ];
        return Some(Reasons::shown_in(Reason::EdgeSpace, shown));
    }
    let useful = if may_be_composed(first) || may_be_composed(second) {
        allowed
    } else {
        allowed.without(Reason::Composition)
    };
    if !is_same(first, second, useful) {
        return None;
    }
    let shown = [marks(first), marks(second)];
    let possible = shown[0].or(shown[1]).and(allowed);
    // One reason is almost always enough.
    let alone = |reason: &Reason| is_same(first, second, ReasonSet::of(*reason));
    if let Some(reason) = possible.iter().find(alone) {
        return Some(Reasons::new(ReasonSet::of(reason), shown));
    }
    let mut needed = possible;
    for reason in possible.iter().rev() {
        if is_same(first, second, needed.without(reason)) {
            needed = needed.without(reason);
        }
    }
    Some(Reasons::new(needed, shown))
}

/// The two texts without most of what they begin with alike, or nothing when they cannot be the
/// same. Most values are simply different, so this is where most of them end.
///
/// No reason hides a plain character or makes two of them alike, apart from the zeros that a
/// number begins with. So nothing after such a character depends on what stands before it.
fn where_they_part<'a>(first: &'a str, second: &'a str) -> Option<[&'a str; 2]> {
    let same = iter::zip(first.bytes(), second.bytes()).take_while(|(a, b)| a == b);
    let (begin, one) = first.as_bytes().split_at(same.count());
    let other = &second.as_bytes()[begin.len()..];
    let is_fixed = |byte: &u8| byte.is_ascii_graphic() && *byte != b'0';
    let last = begin.iter().rposition(is_fixed);
    let is_other = match (one.first(), other.first()) {
        (Some(one), Some(other)) => {
            let is_plain = |byte| is_fixed(byte) || *byte == b'0' && last.is_some();
            is_plain(one) && is_plain(other) && !one.eq_ignore_ascii_case(other)
        }
        _ => one.iter().chain(other).any(is_fixed),
    };
    let from = last.unwrap_or_default();
    (!is_other).then(|| [&first[from..], &second[from..]])
}

/// Whether there can be another way to store these letters. Every character before U+0300, the
/// first accent of its own, has only one, and those are almost all that Latin letters need.
fn may_be_composed(text: &str) -> bool {
    const FIRST_BYTE: u8 = 0xCC;
    text.bytes().any(|byte| byte >= FIRST_BYTE)
}

/// What a text has that can be a reason, whether it is one or not.
fn marks(text: &str) -> ReasonSet {
    let mut found = ReasonSet::EMPTY;
    let mut after_space = false;
    for sign in text.chars() {
        if sign.is_ascii_alphanumeric() {
            found.add(Reason::Case, sign.is_ascii_alphabetic());
            after_space = false;
            continue;
        }
        let is_space = sign.is_whitespace();
        found.add(Reason::DoubleSpace, is_space && after_space);
        found.add(Reason::SpecialSpace, is_special_space(sign));
        found.add(Reason::LineBreak, is_line_break(sign));
        found.add(Reason::Invisible, is_invisible(sign));
        found.add(Reason::Typography, plain(sign) != sign);
        found.add(Reason::Lookalike, latin(sign) != sign);
        found.add(Reason::Case, !sign.is_ascii() && sign.is_alphabetic());
        after_space = is_space || after_space && is_invisible(sign);
    }
    found.add(Reason::EdgeSpace, has_edge_space(text));
    found.add(Reason::LeadingZeros, has_leading_zero(text));
    let is_composed = !may_be_composed(text) || is_nfc_quick(text.chars()) == IsNormalized::Yes;
    found.add(Reason::Composition, !is_composed);
    found
}

fn has_edge_space(text: &str) -> bool {
    let is_visible = |sign: &char| !is_invisible(*sign);
    let ends = [
        text.chars().find(is_visible),
        text.chars().rev().find(is_visible),
    ];
    ends.into_iter().flatten().any(char::is_whitespace)
}

/// Whether the text begins with a zero before another digit.
fn has_leading_zero(text: &str) -> bool {
    let visible = text.chars().filter(|sign| !is_invisible(*sign));
    let mut signs = visible.skip_while(|sign| sign.is_whitespace());
    signs.next() == Some('0') && signs.next().is_some_and(|sign| sign.is_ascii_digit())
}

/// Hashes a text without what these reasons do to it, so that texts for which `is_same` is true
/// have one hash.
pub fn hash(text: &str, set: ReasonSet, hasher: &mut impl Hasher) {
    if is_simple(text, set) {
        let has_case = set.has(Reason::Case);
        for byte in text.bytes() {
            let byte = if has_case {
                byte.to_ascii_lowercase()
            } else {
                byte
            };
            char::from(byte).hash(hasher);
        }
        u32::MAX.hash(hasher);
    } else {
        hash_signs(text, set, hasher);
    }
}

fn hash_signs(text: &str, set: ReasonSet, hasher: &mut impl Hasher) {
    let add = |sign: char| {
        let sign = letter(sign, set);
        if set.has(Reason::Case) {
            without_case(sign).for_each(|sign| sign.hash(hasher));
        } else {
            sign.hash(hasher);
        }
    };
    let signs = Signs::new(text, set);
    if set.has(Reason::Composition) && may_be_composed(text) {
        signs.nfc().for_each(add);
    } else {
        signs.for_each(add);
    }
    // The end of the text, which no character has as its number.
    u32::MAX.hash(hasher);
}

/// Whether no reason but letter case could change anything in this text: visible ASCII characters
/// with single spaces between them. Most texts are like this, and they need no closer look.
fn is_simple(text: &str, set: ReasonSet) -> bool {
    let mut before = b' ';
    for byte in text.bytes() {
        if !byte.is_ascii_graphic() && (byte != b' ' || before == b' ') {
            return false;
        }
        before = byte;
    }
    before != b' ' && !(set.has(Reason::LeadingZeros) && text.starts_with('0'))
}

/// Whether nothing but these reasons tells the two texts apart.
pub fn is_same(first: &str, second: &str, set: ReasonSet) -> bool {
    if is_simple(first, set) && is_simple(second, set) {
        return if set.has(Reason::Case) {
            first.eq_ignore_ascii_case(second)
        } else {
            first == second
        };
    }
    are_same_signs(first, second, set)
}

fn are_same_signs(first: &str, second: &str, set: ReasonSet) -> bool {
    let [one, other] = [first, second].map(|text| Signs::new(text, set));
    let letters = |sign| letter(sign, set);
    match (set.has(Reason::Composition), set.has(Reason::Case)) {
        (false, false) => one.map(letters).eq(other.map(letters)),
        (true, false) => one.nfc().map(letters).eq(other.nfc().map(letters)),
        (false, true) => is_same_without_case(one.map(letters), other.map(letters)),
        (true, true) => is_same_without_case(one.nfc().map(letters), other.nfc().map(letters)),
    }
}

fn is_same_without_case(
    mut one: impl Iterator<Item = char>,
    mut other: impl Iterator<Item = char>,
) -> bool {
    loop {
        match (one.next(), other.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(&b) => {}
            // One letter can become two of them, so from here on all are compared one by one.
            (a, b) => {
                let one = a.into_iter().chain(one).flat_map(without_case);
                let other = b.into_iter().chain(other).flat_map(without_case);
                return one.eq(other);
            }
        }
    }
}

fn letter(sign: char, set: ReasonSet) -> char {
    if sign.is_ascii() {
        return sign;
    }
    let sign = if set.has(Reason::Typography) {
        plain(sign)
    } else {
        sign
    };
    if set.has(Reason::Lookalike) {
        latin(sign)
    } else {
        sign
    }
}

/// The same for every way to write a letter small or capital, in every language alike: the
/// German sharp s is `SS` as a capital, and the Greek sigma has two small ones. Only the Turkish
/// i without a dot stays as it is. It shares a capital with the usual i, but both are small.
fn without_case(sign: char) -> impl Iterator<Item = char> {
    let is_done = sign.is_ascii() || sign == '\u{131}';
    let ascii = is_done.then(|| sign.to_ascii_lowercase());
    let other = ascii.is_none().then_some(sign).into_iter();
    let all = other
        .flat_map(char::to_lowercase)
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase);
    iter::chain(ascii, all)
}

/// The characters of a text, with the spaces and the first zeros the way these reasons want them.
struct Signs<'a> {
    rest: Chars<'a>,
    set: ReasonSet,
    after_space: bool,
    /// Nothing but spaces came until now, so a zero can be left out.
    may_skip_zero: bool,
}

impl<'a> Signs<'a> {
    fn new(text: &'a str, set: ReasonSet) -> Self {
        let mut signs = Self {
            rest: text.chars(),
            set,
            after_space: false,
            may_skip_zero: set.has(Reason::LeadingZeros),
        };
        if set.has(Reason::EdgeSpace) {
            let cut = text.trim_matches(|sign: char| sign.is_whitespace() || signs.skips(sign));
            signs.rest = cut.chars();
        }
        signs
    }

    fn skips(&self, sign: char) -> bool {
        self.set.has(Reason::Invisible) && is_invisible(sign)
    }

    fn is_before_digit(&self) -> bool {
        let next = self.rest.clone().find(|sign| !self.skips(*sign));
        next.is_some_and(|sign| sign.is_ascii_digit())
    }
}

impl Iterator for Signs<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        loop {
            let sign = self.rest.next()?;
            if sign.is_ascii_graphic() {
                if self.may_skip_zero && sign == '0' && self.is_before_digit() {
                    continue;
                }
                self.after_space = false;
                self.may_skip_zero = false;
                return Some(sign);
            }
            if self.skips(sign) {
                continue;
            }
            self.may_skip_zero &= sign.is_whitespace() || is_invisible(sign);
            let is_break = self.set.has(Reason::LineBreak) && is_line_break(sign);
            if is_break && sign == '\r' && self.rest.as_str().starts_with('\n') {
                self.rest.next();
            }
            let is_special = || self.set.has(Reason::SpecialSpace) && is_special_space(sign);
            let sign = if is_break || is_special() { ' ' } else { sign };
            let is_space = sign == ' ';
            if is_space && self.after_space && self.set.has(Reason::DoubleSpace) {
                continue;
            }
            self.after_space = is_space;
            return Some(sign);
        }
    }
}

#[cfg(test)]
mod tests;
