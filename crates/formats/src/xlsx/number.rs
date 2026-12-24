//! Numbers of a sheet, written so that one number always gives one text.
//!
//! A program keeps `0.3` as a sum of halves, quarters and so on, and can write it into the file as
//! `0.30000000000000004`. Excel shows 15 digits, so a person never sees the rest, and neither does the
//! comparison. The digits of a long whole number stay, because it can be the number of an account.
//! Only a huge one written with a power of ten, like `6.353710903019999E+262`, was surely counted.

/// The digits that Excel keeps.
const CERTAIN: usize = 15;
/// A number with its first digit further to the right than this is written with a power of ten, and
/// so is a longer whole number.
const SMALLEST: i64 = -6;
const LONGEST: i64 = 21;
/// Zeros after the point with which a number can still be copied as it is.
const FEW_ZEROS: &str = "0.000000";

/// A number as the file has it: digits without zeros at both ends and the power of ten of the last
/// one. Zero has no digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    is_negative: bool,
    digits: String,
    power: i64,
}

/// Adds the number to `text`, or nothing when it is not a number.
pub fn add_number(written: &str, text: &mut String) -> bool {
    if is_simple(written) {
        text.push_str(written);
        return true;
    }
    let number = Written::read(written);
    if let Some(number) = &number {
        let is_counted = written.contains(['e', 'E']) && number.size() >= LONGEST;
        number.clone().without_noise(is_counted).add_to(text);
    }
    number.is_some()
}

/// Whether the number is already written the way it should be, as almost every one is.
fn is_simple(written: &str) -> bool {
    let number = written.strip_prefix('-').unwrap_or(written);
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (number, None),
    };
    let are_digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let is_whole = are_digits(whole) && (whole == "0" || !whole.starts_with('0'));
    let is_fraction = |fraction: &str| {
        are_digits(fraction) && !fraction.ends_with('0') && !number.starts_with(FEW_ZEROS)
    };
    number.len() <= CERTAIN && is_whole && fraction.is_none_or(is_fraction) && written != "-0"
}

impl Written {
    pub fn read(text: &str) -> Option<Self> {
        let (is_negative, rest) = match text.as_bytes().first()? {
            b'-' => (true, &text[1..]),
            b'+' => (false, &text[1..]),
            _ => (false, text),
        };
        let (number, exponent) = match rest.split_once(['e', 'E']) {
            Some((number, exponent)) => (number, exponent.parse::<i16>().ok()?),
            None => (rest, 0),
        };
        let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
        let mut digits = String::with_capacity(number.len());
        digits.push_str(whole);
        digits.push_str(fraction);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let power = i64::from(exponent) - i64::try_from(fraction.len()).ok()?;
        let digits = digits.trim_start_matches('0').to_owned();
        let number = Self {
            is_negative: is_negative && !digits.is_empty(),
            digits,
            power,
        };
        Some(number.without_zeros())
    }

    fn without_zeros(mut self) -> Self {
        let kept = self.digits.trim_end_matches('0').len();
        self.power += count(self.digits.len() - kept);
        self.digits.truncate(kept);
        if kept == 0 {
            self.power = 0;
        }
        self
    }

    /// The first 15 digits, when all the others stand after the decimal point, or in any place of a
    /// number that was counted.
    fn without_noise(mut self, is_counted: bool) -> Self {
        let Some(noise) = self.digits.len().checked_sub(CERTAIN).filter(|&n| n > 0) else {
            return self;
        };
        let power = self.power + count(noise);
        if power > 0 && !is_counted {
            return self;
        }
        let is_up = self.digits.as_bytes()[CERTAIN] >= b'5';
        self.digits.truncate(CERTAIN);
        self.power = power;
        if is_up {
            let nines = self.digits.len() - self.digits.trim_end_matches('9').len();
            self.digits.truncate(CERTAIN - nines);
            self.power += count(nines);
            // The nines at the end are gone, so the last digit always has a next one.
            let last = self.digits.pop();
            let next = last.and_then(|last| char::from_u32(u32::from(last) + 1));
            self.digits.push(next.unwrap_or('1'));
        }
        self.without_zeros()
    }

    /// The first of the digits is a multiple of ten to this power.
    fn size(&self) -> i64 {
        self.power + count(self.digits.len()) - 1
    }

    fn add_to(&self, text: &mut String) {
        if self.is_negative {
            text.push('-');
        }
        let zeros = |text: &mut String, count: i64| (0..count).for_each(|_| text.push('0'));
        let size = self.size();
        let is_account = self.digits.len() > CERTAIN && self.power >= 0;
        if self.digits.is_empty() {
            text.push('0');
        } else if !(SMALLEST..LONGEST).contains(&size) && !is_account {
            let (first, rest) = self.digits.split_at(1);
            text.push_str(first);
            if !rest.is_empty() {
                text.push('.');
                text.push_str(rest);
            }
            text.push('E');
            text.push(if size < 0 { '-' } else { '+' });
            text.push_str(&size.unsigned_abs().to_string());
        } else if self.power >= 0 {
            text.push_str(&self.digits);
            zeros(text, self.power);
        } else if size < 0 {
            text.push_str("0.");
            zeros(text, -size - 1);
            text.push_str(&self.digits);
        } else {
            let whole = self.digits.len() - usize::try_from(-self.power).unwrap_or_default();
            text.push_str(&self.digits[..whole]);
            text.push('.');
            text.push_str(&self.digits[whole..]);
        }
    }

    /// This number of days as thousandths of a second, or nothing for one that is no date.
    pub fn milliseconds(&self) -> Option<i64> {
        const DAY: i128 = 24 * 60 * 60 * 1000;
        if self.is_negative || self.size() > 6 {
            return None;
        }
        // 25 digits are far more than any program writes, and they fit after the multiplication.
        let extra = self.digits.len().saturating_sub(25);
        let digits = &self.digits[..self.digits.len() - extra];
        let all: i128 = if digits.is_empty() {
            0
        } else {
            digits.parse().ok()?
        };
        let power = u32::try_from(-(self.power + count(extra)));
        let milliseconds = all * DAY;
        i64::try_from(match power {
            Ok(places) => {
                let unit = 10_i128.checked_pow(places)?;
                (milliseconds + unit / 2) / unit
            }
            Err(_) => milliseconds * 10_i128.pow(u32::try_from(self.power).ok()?),
        })
        .ok()
    }
}

fn count(digits: usize) -> i64 {
    i64::try_from(digits).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn number(written: &str) -> Option<String> {
        let mut text = String::new();
        add_number(written, &mut text).then_some(text)
    }

    #[test]
    fn one_number_has_one_text() {
        for (written, expected) in [
            ("5", "5"),
            ("-1234.5", "-1234.5"),
            ("0", "0"),
            ("-0", "0"),
            ("0.0", "0"),
            ("007.50", "7.5"),
            ("+5", "5"),
            (".5", "0.5"),
            ("5.", "5"),
            ("1E+300", "1E+300"),
            ("1.5e-10", "1.5E-10"),
            ("1e-320", "1E-320"),
            ("0.000001", "0.000001"),
            ("0.0000001", "1E-7"),
            ("1.2E3", "1200"),
            ("123456789012345678", "123456789012345678"),
            ("12345678901234567890", "12345678901234567890"),
            ("1.2345678901234568E+16", "12345678901234568"),
            ("1000000000000000000000", "1E+21"),
            ("12345678901234567890123456", "12345678901234567890123456"),
            ("12345678901234567890123450", "12345678901234567890123450"),
            ("6.353710903019999E+262", "6.35371090302E+262"),
            ("9.9999999999999999E+99", "1E+100"),
            ("1.2345678901234568E+20", "123456789012345680000"),
            ("0.30000000000000004", "0.3"),
            ("0.7999999999999999", "0.8"),
            ("9.9999999999999999", "10"),
            ("-19.989999999999998", "-19.99"),
            ("0.33333333333333331", "0.333333333333333"),
            ("0.66666666666666663", "0.666666666666667"),
            ("1234567.8900000001", "1234567.89"),
            ("12345678901234567.5", "12345678901234567.5"),
        ] {
            assert_eq!(number(written).as_deref(), Some(expected), "{written}");
        }
        for text in [
            "", " ", "x", "1,5", "1e", "1e+", "--1", "1.2.3", "NaN", "inf", "0x1F", "1 000", ".",
        ] {
            assert_eq!(number(text), None, "{text}");
        }
    }

    #[test]
    fn a_day_becomes_thousandths_of_a_second() {
        let milliseconds = |text| Written::read(text).and_then(|number| number.milliseconds());
        assert_eq!(milliseconds("1"), Some(86_400_000));
        assert_eq!(milliseconds("0"), Some(0));
        assert_eq!(milliseconds("1.5"), Some(129_600_000));
        assert_eq!(milliseconds("20"), Some(20 * 86_400_000));
        // A third of a day is 8 hours, whatever is lost after the last digit.
        assert_eq!(milliseconds("0.33333333333333331"), Some(28_800_000));
        assert_eq!(milliseconds("0.41666666666666669"), Some(36_000_000));
        assert_eq!(milliseconds("1e-300"), None);
        assert_eq!(milliseconds("-1"), None);
        assert_eq!(milliseconds("1e10"), None);
    }

    proptest! {
        /// The text is the same number, as far as 15 digits go, and writing it again changes nothing.
        #[test]
        fn no_number_becomes_another_one(number in any::<f64>().prop_filter("a number", |n| n.is_finite()), small in -1e9..1e9) {
            for number in [number, small] {
                for written in [format!("{number}"), format!("{number:e}")] {
                    let text = super::tests::number(&written).expect("a number");
                    prop_assert_eq!(super::tests::number(&text), Some(text.clone()));
                    let read: f64 = text.parse().expect("a number");
                    prop_assert!((read - number).abs() <= number.abs() * 1e-14, "{} and {}", written, text);
                }
            }
        }
    }
}
