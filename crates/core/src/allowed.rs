//! Differences that a person counts as the same value.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::Cell;
use crate::reason::{Reason, ReasonSet};
use crate::value::{Exact, Number, Value};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Allowed {
    /// Capital and small letters.
    pub case: bool,
    /// Zeros at the start, as in `007` and `7`.
    pub zeros: bool,
    /// Words that mean an empty cell, such as `NULL`.
    pub empty_words: Vec<String>,
    /// Numbers that are not further apart than this.
    pub distance: Option<Distance>,
}

/// How far apart two numbers can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Distance(pub(crate) Number);

impl Distance {
    /// Reads `0.01`: digits, and a point before the fraction.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let is_plain = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.');
        let value = Value::read(Cell::written(text)).filter(|_| is_plain)?;
        match value.exact(0)? {
            Exact::Number(number) => Some(Self(number)),
            Exact::Date(_) => None,
        }
    }

    /// The largest one between a number and the same number rounded to so many decimals.
    pub(crate) const fn of_rounding(decimals: i64) -> Self {
        Self(Number::half_of(decimals))
    }
}

impl fmt::Display for Distance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Allowed {
    pub(crate) const NONE: Self = Self {
        case: false,
        zeros: false,
        empty_words: Vec::new(),
        distance: None,
    };

    /// Reasons that do not make another value of a text.
    pub(crate) fn ignored(&self) -> ReasonSet {
        let mut ignored = ReasonSet::WRITING;
        ignored.add(Reason::Case, self.case);
        ignored.add(Reason::LeadingZeros, self.zeros);
        ignored
    }

    /// Whether the person said that this word means an empty cell.
    pub(crate) fn is_empty_word(&self, text: &str) -> bool {
        let mut words = self.empty_words.iter();
        words.any(|word| word.trim().eq_ignore_ascii_case(text.trim()))
    }
}
