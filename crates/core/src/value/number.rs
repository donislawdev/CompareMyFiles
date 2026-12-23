//! A number the way people write it: `1 234,50 z\u{142}`, `1,234.50`, `(120.00)`, `5%`, `1.5E+10`.

use core::fmt;

use super::currency::Currency;
use super::has_digit;

/// More digits than this do not fit into 128 bits.
const DIGITS: u32 = 38;
/// Excel shows no more, and what a program adds after them is noise: 0.30000000000000004.
const CERTAIN_DIGITS: u32 = 15;

/// The power of ten of the last digit, with a decimal point and with a decimal comma.
type Powers = [Option<i64>; 2];

#[derive(Debug, Clone, Copy)]
pub struct WrittenNumber {
    negative: bool,
    digits: Digits,
    powers: Powers,
    /// Digits after the decimal sign as written, so 2 for `5.00`. For both notations.
    pub decimals: [i64; 2],
    /// How many digits this way of writing keeps: those before the exponent, or the 15 that a
    /// spreadsheet keeps.
    kept: u32,
    pub currency: Option<Currency>,
}

/// `digits` times ten to this `power`. The last digit is never a zero, so one number is written
/// in only one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Number {
    negative: bool,
    digits: u128,
    power: i64,
}

impl WrittenNumber {
    pub fn read(text: &str) -> Option<Self> {
        let mut rest = text;
        let mut negative = None;
        if let Some(inside) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
            // How accountants write a negative number.
            (rest, negative) = (inside.trim(), Some(true));
        }
        let mut currency = None;
        // The sign can stand on both sides of the currency: -$5 and $-5.
        for _ in 0..2 {
            if rest.starts_with(|c: char| c.is_ascii_digit()) {
                break;
            }
            if negative.is_none()
                && let Some((sign, after)) = sign_before(rest)
            {
                (rest, negative) = (after, Some(sign));
            }
            if currency.is_none()
                && let Some((found, after)) = Currency::before(rest)
            {
                (rest, currency) = (after, Some(found));
            }
            if negative.is_none() && currency.is_none() {
                break;
            }
        }
        // A word with a digit in it ends here.
        if !rest.starts_with(|c: char| matches!(c, '0'..='9' | '.' | ',')) {
            return None;
        }
        let mut percent = false;
        if !rest.ends_with(|c: char| c.is_ascii_digit()) {
            if let Some(before) = rest.strip_suffix('%') {
                (rest, percent) = (before.trim_end(), true);
            } else if currency.is_none()
                && let Some((found, before)) = Currency::after(rest)
            {
                (rest, currency) = (before, Some(found));
            }
            if negative.is_none()
                && let Some(before) = rest.strip_suffix(['-', '\u{2212}'])
            {
                (rest, negative) = (before.trim_end(), Some(true));
            }
        }
        if percent && currency.is_some() {
            return None;
        }
        let (body, exponent) = split_exponent(rest)?;
        let (digits, mut powers) = read_body(body, exponent.is_some())?;
        let shift = exponent.unwrap_or(0) - if percent { 2 } else { 0 };
        let mut decimals = [0; 2];
        for (power, decimals) in powers.iter_mut().zip(&mut decimals) {
            let Some(power) = power else { continue };
            let written = *power + shift;
            *decimals = (i64::from(digits.zeros) - written).max(0);
            *power = if digits.all == 0 { 0 } else { written };
        }
        let mantissa = || body.bytes().filter(u8::is_ascii_digit).count();
        let kept = exponent.and_then(|_| u32::try_from(mantissa()).ok());
        Some(Self {
            negative: negative == Some(true) && digits.all != 0,
            digits,
            powers,
            decimals,
            kept: kept.unwrap_or(CERTAIN_DIGITS),
            currency,
        })
    }

    pub const fn fits(&self, notation: usize) -> bool {
        self.powers[notation].is_some()
    }

    pub fn exact(&self, notation: usize) -> Option<Number> {
        let power = self.powers[notation].filter(|_| !self.digits.cut)?;
        Some(Number {
            negative: self.negative,
            digits: self.digits.all,
            power,
        })
    }

    pub fn is_same(&self, notation: usize, other: &Self, notation_of_other: usize) -> bool {
        let (one, two) = (&self.digits, &other.digits);
        let is_noise = one.count.max(two.count) > CERTAIN_DIGITS;
        if self.negative != other.negative || (one.all != two.all && !is_noise) {
            return false;
        }
        let (Some(a), Some(b)) = (self.exact(notation), other.exact(notation_of_other)) else {
            return false;
        };
        a == b
            || is_noise
                && (one.rounded(a.power) == Some((two.all, b.power))
                    || two.rounded(b.power) == Some((one.all, a.power)))
    }

    /// Whether `short` is this number rounded to so many decimals, and this one has more.
    pub fn is_rounded(&self, notation: usize, short: Number, decimals: i64) -> bool {
        let half = Number::half_of(decimals);
        let is_near = |exact: Number| exact.is_within(short, half);
        self.decimals[notation] > decimals && self.exact(notation).is_some_and(is_near)
    }

    /// Whether the last digits of this number became zeros in `short`, as in `1.23457E+15` or in
    /// a spreadsheet, which keeps 15 of them.
    pub fn is_cut(&self, notation: usize, short: &Self, notation_of_short: usize) -> bool {
        let (Some(long), Some(end)) = (self.exact(notation), short.exact(notation_of_short)) else {
            return false;
        };
        // The place of the last digit that is kept.
        let unit = long.power + i64::from(self.digits.count) - i64::from(short.kept);
        let one = Number {
            negative: false,
            digits: 1,
            power: unit,
        };
        self.digits.count > short.kept && end.power >= unit && long.is_within(end, one)
    }
}

impl Number {
    /// Half of the last decimal, so 0.005 for two of them.
    pub const fn half_of(decimals: i64) -> Self {
        Self {
            negative: false,
            digits: 5,
            power: -decimals - 1,
        }
    }

    /// Whether two numbers are not further apart than this. Counted exactly, and `false` for the
    /// few that are too long to count with.
    pub fn is_within(self, other: Self, distance: Self) -> bool {
        let power = self.power.min(other.power).min(distance.power);
        let whole = |number: Self| {
            let shift = u32::try_from(number.power - power).ok()?;
            number.digits.checked_mul(10_u128.checked_pow(shift)?)
        };
        let far = |one: u128, two: u128| {
            if self.negative == other.negative {
                Some(one.abs_diff(two))
            } else {
                one.checked_add(two)
            }
        };
        let apart = whole(self).zip(whole(other)).and_then(|(a, b)| far(a, b));
        apart.zip(whole(distance)).is_some_and(|(a, b)| a <= b)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.negative { "-" } else { "" };
        if self.power >= 0 {
            let zeros = usize::try_from(self.power).unwrap_or(0);
            return write!(f, "{sign}{}{:0<zeros$}", self.digits, "");
        }
        let decimals = usize::try_from(-self.power).unwrap_or(0);
        let digits = alloc::format!("{:0>1$}", self.digits, decimals + 1);
        let (whole, fraction) = digits.split_at(digits.len() - decimals);
        write!(f, "{sign}{whole}.{fraction}")
    }
}

/// Whether the number is negative, and the rest.
fn sign_before(text: &str) -> Option<(bool, &str)> {
    let minus = text.strip_prefix(['-', '\u{2212}']);
    let plus = || Some((false, text.strip_prefix('+')?));
    let (negative, rest) = minus.map(|rest| (true, rest)).or_else(plus)?;
    Some((negative, rest.trim_start()))
}

/// Splits `1.5E+10`. The exponent has a sign, as every program writes it, or the number has a
/// fraction. `1E5` is a code much more often than a number.
fn split_exponent(text: &str) -> Option<(&str, Option<i64>)> {
    let Some((body, exponent)) = text.split_once(['e', 'E']) else {
        return Some((text, None));
    };
    let (negative, digits) = match exponent.as_bytes().first()? {
        b'-' => (true, &exponent[1..]),
        b'+' => (false, &exponent[1..]),
        _ if body.contains(['.', ',']) => (false, exponent),
        _ => return None,
    };
    let is_number = (1..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let power: i64 = digits.parse().ok().filter(|_| is_number)?;
    Some((body, Some(if negative { -power } else { power })))
}

/// The digits of a number without the zeros at both ends.
#[derive(Debug, Clone, Copy, Default)]
struct Digits {
    all: u128,
    count: u32,
    /// Zeros after the last other digit.
    zeros: u32,
    /// There are too many, so `all` is not the whole number and is like no other one.
    cut: bool,
}

impl Digits {
    fn add(&mut self, digit: u8) {
        if digit == 0 {
            self.zeros = self.zeros.saturating_add(u32::from(self.count > 0));
            return;
        }
        let more = self.zeros.saturating_add(1);
        self.cut |= self.count.saturating_add(more) > DIGITS;
        if !self.cut {
            // Almost every digit comes right after another one, and `pow` is slow.
            let shift = if more == 1 { 10 } else { 10_u128.pow(more) };
            self.all = self.all * shift + u128::from(digit);
            self.count += more;
        }
        self.zeros = 0;
    }

    /// The first 15 digits, when the others stand after the decimal point.
    fn rounded(&self, power: i64) -> Option<(u128, i64)> {
        let extra = self.count.checked_sub(CERTAIN_DIGITS).filter(|&e| e > 0)?;
        let mut power = power + i64::from(extra);
        if power > 0 {
            return None;
        }
        let unit = 10_u128.pow(extra);
        let mut digits = (self.all + unit / 2) / unit;
        while digits.is_multiple_of(10) {
            digits /= 10;
            power += 1;
        }
        Some((digits, power))
    }
}

/// The digits between two separators, as they come.
#[derive(Default)]
struct Groups {
    separators: u32,
    first: usize,
    /// Digits since the last separator.
    last: usize,
    starts_with_zero: bool,
    /// The groups between the first and the last one do not all have three digits, or two
    /// different signs stand between them.
    broken: bool,
    /// The separator before the last group, and the one before all the others.
    decimal: Option<char>,
    grouping: Option<char>,
}

impl Groups {
    fn separate(&mut self, sign: char) {
        if self.separators == 0 {
            self.first = self.last;
        } else {
            let is_mixed = self.grouping.is_some() && self.grouping != self.decimal;
            self.broken |= self.last != 3 || is_mixed;
            self.grouping = self.decimal;
        }
        self.separators += 1;
        self.decimal = Some(sign);
        self.last = 0;
    }

    /// `1 234 567`: groups of three, and a first one that is shorter or the same.
    const fn is_grouped(&self) -> bool {
        matches!(self.first, 1..=3) && !self.starts_with_zero && !self.broken
    }

    /// The digits after the decimal sign, for a decimal point and for a decimal comma.
    fn fractions(&self) -> [Option<usize>; 2] {
        let Some(last_sign) = self.decimal else {
            // `007` is a code and not the number 7.
            let is_number = self.last == 1 || !self.starts_with_zero;
            return [is_number.then_some(0); 2];
        };
        let all_grouped =
            self.is_grouped() && self.last == 3 && self.grouping.is_none_or(|g| g == last_sign);
        let has_fraction = self.last > 0
            && if self.separators == 1 {
                self.first <= 1 || !self.starts_with_zero
            } else {
                self.is_grouped() && self.grouping != Some(last_sign)
            };
        ['.', ','].map(|decimal| {
            if last_sign == decimal {
                has_fraction.then_some(self.last)
            } else {
                all_grouped.then_some(0)
            }
        })
    }
}

/// The digits, and the power of ten of the last one in each notation that fits.
fn read_body(text: &str, has_exponent: bool) -> Option<(Digits, Powers)> {
    let mut digits = Digits::default();
    let mut groups = Groups::default();
    for sign in text.chars() {
        match sign {
            '0'..='9' => {
                groups.starts_with_zero |=
                    groups.separators == 0 && groups.last == 0 && sign == '0';
                groups.last += 1;
                digits.add(sign as u8 - b'0');
            }
            '.' | ',' => groups.separate(sign),
            // Every space and every apostrophe counts as one sign.
            ' ' | '\u{A0}' | '\u{202F}' | '\u{2009}' => groups.separate(' '),
            '\'' | '\u{2019}' => groups.separate('\''),
            _ => return None,
        }
    }
    if !has_digit(text) {
        return None;
    }
    let is_plain = |fraction: &usize| !has_exponent || groups.separators <= 1 && *fraction > 0;
    let power = |fraction: Option<usize>| {
        let fraction = fraction.filter(|f| groups.separators == 0 || is_plain(f))?;
        Some(i64::from(digits.zeros) - i64::try_from(fraction).ok()?)
    };
    let powers = groups.fractions().map(power);
    powers
        .iter()
        .any(Option::is_some)
        .then_some((digits, powers))
}
