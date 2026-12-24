//! What the values of one column say about the way they are written.

use crate::Cell;
use crate::value::{Currency, NOTATIONS, Value, ValueKind, has_digit};

/// What all values of one column allow.
#[derive(Debug, Clone, Copy)]
pub struct Profile {
    numbers: [bool; 2],
    dates: [bool; 2],
    pub currency: Option<Currency>,
    /// The most decimals of a number here, in both notations.
    pub decimals: [i64; 2],
}

impl Profile {
    pub const NEW: Self = Self {
        numbers: [true; 2],
        dates: [true; 2],
        currency: None,
        decimals: [0; 2],
    };

    /// Nothing here is a number or a date.
    const TEXT: Self = Self {
        numbers: [false; 2],
        dates: [false; 2],
        currency: None,
        decimals: [0; 2],
    };

    /// A word without a digit, such as `none`, says nothing. Anything else with a digit that is
    /// not a number, such as `007` or `1.2.3`, shows that these are codes.
    pub fn add(&mut self, cell: Cell, value: Option<Value>) {
        let Some(value) = value else {
            if has_digit(cell.text) && cell.is_only_signs() {
                *self = Self::TEXT;
            }
            return;
        };
        let (kept, other) = match value.kind() {
            ValueKind::Number => (&mut self.numbers, &mut self.dates),
            ValueKind::Date => (&mut self.dates, &mut self.numbers),
        };
        *other = [false; 2];
        for notation in NOTATIONS {
            kept[notation] &= value.fits(notation);
        }
        for (most, decimals) in self.decimals.iter_mut().zip(value.decimals()) {
            *most = decimals.max(*most);
        }
        if let Some(currency) = value.currency() {
            // Amounts in different money are not one kind of number.
            if self.currency.is_some_and(|known| known != currency) {
                self.numbers = [false; 2];
            }
            self.currency = Some(currency);
        }
    }

    pub const fn is_text(&self) -> bool {
        matches!((self.numbers, self.dates), ([false, false], [false, false]))
    }

    pub const fn allows(&self, kind: ValueKind) -> [bool; 2] {
        match kind {
            ValueKind::Number => self.numbers,
            ValueKind::Date => self.dates,
        }
    }
}
