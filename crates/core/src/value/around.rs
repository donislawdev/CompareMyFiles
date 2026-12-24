//! What stands around the digits of a number: a sign, a currency, a percent sign.

use super::currency::Currency;

pub struct Around<'a> {
    /// What is left between them.
    pub body: &'a str,
    /// What the sign says, when there is one.
    pub negative: Option<bool>,
    pub currency: Option<Currency>,
    pub is_percent: bool,
}

impl<'a> Around<'a> {
    /// Nothing when this cannot be a number.
    pub fn read(text: &'a str) -> Option<Self> {
        // How accountants write a negative number. With a sign inside, as in `(-5)`, nobody can tell
        // which number is meant, so that is a text.
        let inside = text.strip_prefix('(').and_then(|t| t.strip_suffix(')'));
        let mut found = Self {
            body: inside.map_or(text, str::trim),
            negative: inside.map(|_| true),
            currency: None,
            is_percent: false,
        };
        found.read_before();
        // A word with a digit in it ends here.
        let begins = |c: char| matches!(c, '0'..='9' | '.' | ',');
        if !found.body.starts_with(begins) {
            return None;
        }
        if !found.body.ends_with(|c: char| c.is_ascii_digit()) {
            found.read_after();
        }
        (!found.is_percent || found.currency.is_none()).then_some(found)
    }

    fn read_before(&mut self) {
        // The sign can stand on both sides of the currency: -$5 and $-5.
        for _ in 0..2 {
            if self.body.starts_with(|c: char| c.is_ascii_digit()) {
                return;
            }
            if self.negative.is_none()
                && let Some((sign, after)) = sign_before(self.body)
            {
                (self.body, self.negative) = (after, Some(sign));
            }
            if self.currency.is_none()
                && let Some((found, after)) = Currency::before(self.body)
            {
                (self.body, self.currency) = (after, Some(found));
            }
            if self.negative.is_none() && self.currency.is_none() {
                return;
            }
        }
    }

    fn read_after(&mut self) {
        if let Some(before) = self.body.strip_suffix('%') {
            (self.body, self.is_percent) = (before.trim_end(), true);
        } else if self.currency.is_none()
            && let Some((found, before)) = Currency::after(self.body)
        {
            (self.body, self.currency) = (before, Some(found));
        }
        if self.negative.is_none()
            && let Some(before) = self.body.strip_suffix(['-', '\u{2212}'])
        {
            (self.body, self.negative) = (before.trim_end(), Some(true));
        }
    }
}

/// Whether the number is negative, and the rest.
fn sign_before(text: &str) -> Option<(bool, &str)> {
    let minus = text.strip_prefix(['-', '\u{2212}']);
    let plus = || Some((false, text.strip_prefix('+')?));
    let (negative, rest) = minus.map(|rest| (true, rest)).or_else(plus)?;
    Some((negative, rest.trim_start()))
}
