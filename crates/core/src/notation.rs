//! How numbers and dates are written, as far as a person says it.

use crate::Side;
use crate::value::ValueKind;

/// What the person says about numbers and dates, or what the rest of a file shows. It counts
/// only where the values of a column do not show it themselves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Notation {
    /// Only the same text is the same value.
    pub exact: bool,
    /// For the first and for the second file.
    pub decimal: [Option<DecimalSign>; 2],
    pub dates: [Option<DateOrder>; 2],
}

/// What stands before the fraction of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalSign {
    /// `1,234.50`
    Point,
    /// `1.234,50`
    Comma,
}

/// What comes first in a date like `03/04/2026`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateOrder {
    DayFirst,
    MonthFirst,
}

impl Notation {
    /// The two files are written in different ways, so the same text in both can have two
    /// values.
    #[must_use]
    pub fn is_mixed(&self) -> bool {
        let differs = |known: bool, same: bool| known && !same;
        let [decimal, other_decimal] = self.decimal;
        let [dates, other_dates] = self.dates;
        differs(
            decimal.and(other_decimal).is_some(),
            decimal == other_decimal,
        ) || differs(dates.and(other_dates).is_some(), dates == other_dates)
    }

    /// The answer for this file, as a place in `NOTATIONS`.
    pub(crate) fn said(&self, kind: ValueKind, side: Side) -> Option<usize> {
        match kind {
            ValueKind::Number => self.decimal[side.index()].map(|sign| match sign {
                DecimalSign::Point => 0,
                DecimalSign::Comma => 1,
            }),
            ValueKind::Date => self.dates[side.index()].map(|order| match order {
                DateOrder::DayFirst => 0,
                DateOrder::MonthFirst => 1,
            }),
        }
    }

    pub(crate) fn say(&mut self, kind: ValueKind, side: Side, notation: usize) {
        let is_first = notation == 0;
        match kind {
            ValueKind::Number => {
                let (point, comma) = (DecimalSign::Point, DecimalSign::Comma);
                self.decimal[side.index()] = Some(if is_first { point } else { comma });
            }
            ValueKind::Date => {
                let (day, month) = (DateOrder::DayFirst, DateOrder::MonthFirst);
                self.dates[side.index()] = Some(if is_first { day } else { month });
            }
        }
    }
}
