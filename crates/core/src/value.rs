//! A text read as a number or a date.
//!
//! People write both in two ways: with a decimal point or a decimal comma, and with the day or
//! the month first. One text often fits both, so `1,234` has two values until something else in
//! its column shows which way it was written. Nothing is decided here.

mod around;
mod currency;
mod date;
mod number;

pub use currency::Currency;
pub use date::Moment;
use date::WrittenDate;
pub use number::Number;
use number::WrittenNumber;

use crate::letters::visible;
use crate::sample::hash;
use crate::{Cell, CellKind, Side};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Number,
    Date,
}

/// The two ways to write a number or a date, by their place in every pair of answers here: the
/// decimal point or the day comes first, the decimal comma or the month second.
pub const NOTATIONS: [usize; 2] = [0, 1];

/// What a database writes for no date, alone or before a time.
pub const NO_DATE: &str = "0000-00-00";

/// More letters than this are never a number or a date: `USD`, `10:00Z`, `1.5E+10 PLN`.
const LETTERS: usize = 4;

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
    #[inline]
    pub fn read(cell: Cell) -> Option<Self> {
        Self::read_text(cell.text, cell.kind)
    }

    /// Apart, because a whole cell goes through memory, and a text with its kind does not.
    fn read_text(text: &str, kind: CellKind) -> Option<Self> {
        if matches!(
            kind,
            CellKind::Logical | CellKind::Error | CellKind::Formula
        ) {
            return None;
        }
        let text = visible(text);
        // Most texts end here, because they are words.
        let letters = text.bytes().filter(u8::is_ascii_alphabetic);
        if !has_digit(text) || letters.take(LETTERS + 1).count() > LETTERS {
            return None;
        }
        // The number is read in this one place, because then the compiler puts the whole reading of
        // it here. With two of them a large table took 7 percent more time.
        match WrittenNumber::read(text) {
            Some(number) if kind == CellKind::Number => number.of_sheet().map(Self::Number),
            Some(number) => Some(Self::Number(number)),
            None => WrittenDate::read(text).map(Self::Date),
        }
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

    /// How many decimals the number is written with in both notations.
    pub const fn decimals(&self) -> [i64; 2] {
        match self {
            Self::Number(number) => number.decimals,
            Self::Date(_) => [0; 2],
        }
    }

    /// The ways to read two numbers so that they are not further apart than this.
    pub fn near(&self, other: &Self, distance: Number) -> Ways {
        Ways::where_true(|a, b| match (self.exact(a), other.exact(b)) {
            (Some(Exact::Number(one)), Some(Exact::Number(two))) => one.is_within(two, distance),
            _ => false,
        })
    }

    /// Whether `short` is this number with only so many decimals.
    pub fn is_rounded(&self, way: usize, short: &Self, way_of_short: usize, decimals: i64) -> bool {
        match (self, short.exact(way_of_short)) {
            (Self::Number(long), Some(Exact::Number(short))) => {
                long.is_rounded(way, short, decimals)
            }
            _ => false,
        }
    }

    /// Whether `short` is this number with zeros in place of its last digits.
    pub fn is_cut(&self, way: usize, short: &Self, way_of_short: usize) -> bool {
        match (self, short) {
            (Self::Number(long), Self::Number(short)) => long.is_cut(way, short, way_of_short),
            _ => false,
        }
    }

    /// Whether two different numbers can be one that lost its last digits in one of the files.
    /// The column decides about it.
    pub fn may_be_shortened(&self, other: &Self) -> bool {
        let is_short = |short: &Self, long: &Self| {
            let written = short.decimals();
            let is_rounded = |a: usize, b: usize| long.is_rounded(b, short, a, written[a]);
            !Ways::where_true(|a, b| is_rounded(a, b) || long.is_cut(b, short, a)).is_empty()
        };
        is_short(self, other) || is_short(other, self)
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
/// has a zero in every language: `#DIV/0!`, `#DZIEL/0!`. A database writes `0000-00-00` for no
/// date.
pub fn has_digit(text: &str) -> bool {
    let is_any = |text: &str| text.bytes().any(|byte| byte.is_ascii_digit());
    let error = text.strip_prefix('#').and_then(|t| t.strip_suffix("/0!"));
    is_any(error.unwrap_or(text)) && !text.starts_with(NO_DATE)
}

/// A hash of what stays of a number or a date however it is written: the digits of a number
/// without the zeros around them, and the numbers of a date in any order.
pub fn outline(cell: Cell) -> Option<u64> {
    match Value::read(cell)? {
        Value::Number(number) => {
            let mut readings = NOTATIONS
                .into_iter()
                .filter_map(|n| number.without_noise(n));
            readings.next().map(|number| hash(&number.signed_digits()))
        }
        Value::Date(_) => {
            let numbers = cell.text.split(|sign: char| !sign.is_ascii_digit());
            let numbers = numbers.map(|digits| digits.trim_start_matches('0'));
            let hashes = numbers.filter(|digits| !digits.is_empty()).map(hash);
            Some(hashes.fold(0, u64::wrapping_add))
        }
    }
}

/// Hashes of a number or a date read in both notations. When only one of them fits, it stands
/// for both.
pub fn hashes(cell: Cell) -> Option<[u64; 2]> {
    let value = Value::read(cell)?;
    let hashes = NOTATIONS.map(|notation| match &value {
        Value::Number(number) => number.without_noise(notation).map(|number| hash(&number)),
        Value::Date(date) => date.moments[notation].map(|moment| hash(&moment)),
    });
    let one = hashes[0].or(hashes[1])?;
    Some([one, hashes[1].unwrap_or(one)])
}

/// The ways in which two cells are one value.
pub fn ways(one: Cell, other: Cell) -> Ways {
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
    pub const ALL: Self = Self(0b1111);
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

    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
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
