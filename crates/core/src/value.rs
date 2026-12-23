//! A text read as a number or a date.
//!
//! People write both in two ways: with a decimal point or a decimal comma, and with the day or
//! the month first. One text often fits both, so `1,234` has two values until something else in
//! its column shows which way it was written. Nothing is decided here.

mod currency;
mod date;
mod number;

pub use currency::Currency;
pub use date::Moment;
use date::WrittenDate;
pub use number::Number;
use number::WrittenNumber;

use crate::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Number,
    Date,
}

/// The two ways to write a number or a date, by their place in every pair of answers here: the
/// decimal point or the day comes first, the decimal comma or the month second.
pub const NOTATIONS: [usize; 2] = [0, 1];

#[derive(Debug, Clone, Copy)]
pub enum Value {
    Number(WrittenNumber),
    Date(WrittenDate),
}

/// What a text means when the way it was written is known. Two equal ones are the same value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Exact {
    Number(Number),
    Date(Moment),
}

impl Value {
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        // Most texts end here, because they are words.
        if !has_digit(text) {
            return None;
        }
        let date = || WrittenDate::read(text).map(Self::Date);
        WrittenNumber::read(text).map(Self::Number).or_else(date)
    }

    pub const fn kind(&self) -> ValueKind {
        match self {
            Self::Number(_) => ValueKind::Number,
            Self::Date(_) => ValueKind::Date,
        }
    }

    /// Whether a value like this can be written this way.
    pub fn fits(&self, notation: usize) -> bool {
        match self {
            Self::Number(number) => number.fits(notation),
            Self::Date(date) => date.moments[notation].is_some(),
        }
    }

    pub fn exact(&self, notation: usize) -> Option<Exact> {
        match self {
            Self::Number(number) => number.exact(notation).map(Exact::Number),
            Self::Date(date) => date.moments[notation].map(Exact::Date),
        }
    }

    /// The values this text can have, each with the notations that give it. Almost always there
    /// is one value, the same in both.
    pub fn readings(&self) -> impl Iterator<Item = (Exact, &'static [usize])> {
        let [one, other] = NOTATIONS.map(|notation| self.exact(notation));
        let is_clear = one == other;
        let of_one: &[usize] = if is_clear { &[0, 1] } else { &[0] };
        let of_other: &[usize] = &[1];
        let all = [(one, of_one), (other.filter(|_| !is_clear), of_other)];
        all.into_iter()
            .filter_map(|(exact, notations)| Some((exact?, notations)))
    }

    /// Whether both ways are possible and give different values.
    pub fn is_unclear(&self) -> bool {
        let [one, other] = NOTATIONS.map(|notation| self.exact(notation));
        one.is_some() && other.is_some() && one != other
    }

    pub const fn currency(&self) -> Option<Currency> {
        match self {
            Self::Number(number) => number.currency,
            Self::Date(_) => None,
        }
    }

    /// The ways to read this text and one of the other file as the same value.
    pub fn ways(&self, other: &Self) -> Ways {
        match (self, other) {
            (Self::Number(one), Self::Number(other)) => {
                Ways::where_true(|a, b| one.is_same(a, other, b))
            }
            (Self::Date(one), Self::Date(other)) => Ways::where_true(|a, b| {
                one.moments[a].is_some() && one.moments[a] == other.moments[b]
            }),
            _ => Ways::NONE,
        }
    }
}

/// Whether there is anything to read in this text. A word such as `none` is neither a number
/// nor a code, so it says nothing about its column. Neither does an Excel error, and one of them
/// has a zero in every language: `#DIV/0!`, `#DZIEL/0!`.
pub fn has_digit(text: &str) -> bool {
    let is_any = |text: &str| text.bytes().any(|byte| byte.is_ascii_digit());
    let error = text.strip_prefix('#').and_then(|t| t.strip_suffix("/0!"));
    is_any(error.unwrap_or(text))
}

/// The ways in which two texts are one value.
pub fn ways(one: &str, other: &str) -> Ways {
    match (Value::read(one), Value::read(other)) {
        (Some(one), Some(other)) => one.ways(&other),
        _ => Ways::NONE,
    }
}

/// A set of ways to read a column of both files: a notation for each of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ways(u8);

impl Ways {
    pub const NONE: Self = Self(0);
    /// Both files are written the same way. Texts that are one value in exactly these ways, such
    /// as `3/4/2026` and `03/04/2026`, are a sign that they are. `1,234` and `1234` are not,
    /// because it matters which way it is.
    pub const ALIKE: Self = Self(0b1001);

    pub fn where_true(mut is_true: impl FnMut(usize, usize) -> bool) -> Self {
        let mut set = 0;
        for first in NOTATIONS {
            for second in NOTATIONS {
                set |= u8::from(is_true(first, second)) << (2 * first + second);
            }
        }
        Self(set)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn has(self, first: usize, second: usize) -> bool {
        self.0 & (1 << (2 * first + second)) != 0
    }

    pub fn all(self) -> impl Iterator<Item = [usize; 2]> {
        let pairs = NOTATIONS
            .into_iter()
            .flat_map(|a| NOTATIONS.map(|b| [a, b]));
        pairs.filter(move |[first, second]| self.has(*first, *second))
    }

    /// Those of them where this file has this notation.
    pub fn with(self, side: Side, notation: usize) -> Self {
        self.and(Self::where_true(|first, second| {
            [first, second][side.index()] == notation
        }))
    }

    /// Those of them with the highest count.
    pub fn most(self, count: impl Fn([usize; 2]) -> usize) -> Self {
        let most = self.all().map(&count).max();
        self.and(Self::where_true(|a, b| Some(count([a, b])) == most))
    }

    /// Whether more than one way is left for this file.
    pub fn is_open(self, side: Side) -> bool {
        NOTATIONS
            .into_iter()
            .all(|notation| self.all().any(|way| way[side.index()] == notation))
    }
}

#[cfg(test)]
mod tests;
