//! A date with a year of four digits, with or without a time: `2026-04-03`, `3.4.2026 15:30`,
//! `2026-04-03T10:00:00+02:00`, `4/3/2026 5:30 PM`. Or a time alone: `15:30`, `3:30 PM`, and also
//! `36:15`, which is how long something took.

const DAY: i64 = 24 * 60 * 60;
/// The most digits of hours that are longer than a day: more than a hundred years.
const HOURS: usize = 6;

/// A point in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Moment {
    seconds: i64,
    nanos: u32,
    known: Known,
}

/// What a text says about its moment. Two moments with different answers are never the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Known {
    /// Nobody knows in which time zone.
    Day,
    /// The time zone too, so the seconds are counted in UTC.
    DayAndZone,
    /// The time alone.
    Time,
}

#[derive(Debug, Clone, Copy)]
pub struct WrittenDate {
    /// With the day first and with the month first.
    pub moments: [Option<Moment>; 2],
}

impl WrittenDate {
    pub fn read(text: &str) -> Option<Self> {
        let mut rest = Rest(text.as_bytes());
        let Some(days) = read_days(&mut rest) else {
            // Every text that is no number and no date comes here, and almost none is a time.
            let is_time = text.bytes().take(HOURS + 1).any(|sign| sign == b':');
            let time = is_time.then(|| read_time_alone(text)).flatten()?;
            return Some(Self {
                moments: [Some(time); 2],
            });
        };
        let time = if rest.0.is_empty() {
            Moment {
                seconds: 0,
                nanos: 0,
                known: Known::Day,
            }
        } else {
            rest.one_of(b"T ")?;
            read_time(&mut rest)?
        };
        let moments = days.map(|day| {
            Some(Moment {
                seconds: day? * DAY + time.seconds,
                ..time
            })
        });
        let is_date = rest.0.is_empty() && moments.iter().any(Option::is_some);
        is_date.then_some(Self { moments })
    }
}

/// What is still to be read.
struct Rest<'a>(&'a [u8]);

impl Rest<'_> {
    /// The next digits and how many there are, not more than `longest`.
    fn number(&mut self, longest: usize) -> Option<(u32, usize)> {
        let digits = self.0.iter().take_while(|byte| byte.is_ascii_digit());
        let count = digits.take(longest).count();
        let (digits, rest) = self.0.split_at(count);
        self.0 = rest;
        let add = |number: u32, digit: &u8| number * 10 + u32::from(digit - b'0');
        (count > 0).then(|| (digits.iter().fold(0, add), count))
    }

    fn one_of(&mut self, signs: &[u8]) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        let found = signs.contains(first).then_some(*first)?;
        self.0 = rest;
        Some(found)
    }

    /// Exactly two digits, up to `last`.
    fn two(&mut self, last: u32) -> Option<i64> {
        let (number, count) = self.number(2)?;
        (count == 2 && number <= last).then_some(i64::from(number))
    }
}

/// The day counted from 1970, with the day first and with the month first.
fn read_days(rest: &mut Rest) -> Option<[Option<i64>; 2]> {
    let (first, length) = rest.number(4)?;
    let sign = rest.one_of(b"-./")?;
    let (second, _) = rest.number(2)?;
    rest.one_of(&[sign])?;
    let (third, last_length) = rest.number(4)?;
    match (length, last_length) {
        (4, 1 | 2) => Some([day(first, second, third); 2]),
        // No country writes the month first with dots.
        (1 | 2, 4) if sign == b'.' => Some([day(third, second, first), None]),
        (1 | 2, 4) => Some([day(third, second, first), day(third, first, second)]),
        _ => None,
    }
}

/// Days since 1 January 1970, by the calendar of today for every year.
fn day(year: u32, month: u32, day: u32) -> Option<i64> {
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let length = match month {
        2 => 28 + u32::from(is_leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if year == 0 || !(1..=12).contains(&month) || !(1..=length).contains(&day) {
        return None;
    }
    // A year that begins in March has its leap day at the end.
    let (year, month) = if month > 2 {
        (i64::from(year), i64::from(month) - 3)
    } else {
        (i64::from(year) - 1, i64::from(month) + 9)
    };
    let leap_days = year / 4 - year / 100 + year / 400;
    let of_year = (153 * month + 2) / 5 + i64::from(day) - 1;
    Some(year * 365 + leap_days + of_year - 719_468)
}

/// A time without a day. A zone needs a day, because it can change the day.
#[cold]
fn read_time_alone(text: &str) -> Option<Moment> {
    let mut rest = Rest(text.as_bytes());
    let time = read_time(&mut rest).or_else(|| {
        rest = Rest(text.as_bytes());
        read_long_time(&mut rest)
    })?;
    let is_alone = rest.0.is_empty() && time.known != Known::DayAndZone;
    is_alone.then_some(Moment {
        known: Known::Time,
        ..time
    })
}

/// More hours than a day has. With a zero before them, as in `007:15`, it is a code.
fn read_long_time(rest: &mut Rest) -> Option<Moment> {
    let is_code = rest.0.starts_with(b"0");
    let (hours, _) = rest.number(HOURS)?;
    rest.one_of(b":")?;
    let (seconds, nanos) = read_minutes(rest)?;
    (hours >= 24 && !is_code).then_some(Moment {
        seconds: i64::from(hours) * 3600 + seconds,
        nanos,
        known: Known::Day,
    })
}

/// The time as if the day were 1 January 1970.
fn read_time(rest: &mut Rest) -> Option<Moment> {
    let (hour, _) = rest.number(2)?;
    rest.one_of(b":")?;
    let (seconds, nanos) = read_minutes(rest)?;
    let hour = read_half_of_day(rest, hour)?;
    let zone = read_zone(rest)?;
    let known = if zone.is_some() {
        Known::DayAndZone
    } else {
        Known::Day
    };
    Some(Moment {
        seconds: hour * 3600 + seconds - zone.unwrap_or(0),
        nanos,
        known,
    })
}

/// The seconds after the full hour, and the nanoseconds after them.
fn read_minutes(rest: &mut Rest) -> Option<(i64, u32)> {
    let minute = rest.two(59)?;
    let (mut second, mut nanos) = (0, 0);
    if rest.one_of(b":").is_some() {
        second = rest.two(59)?;
        if rest.one_of(b".").is_some() {
            let (fraction, count) = rest.number(9)?;
            nanos = fraction * 10_u32.pow(u32::try_from(9 - count).ok()?);
        }
    }
    Some((minute * 60 + second, nanos))
}

/// The hour of the day, after `AM` or `PM` when there is one.
fn read_half_of_day(rest: &mut Rest, hour: u32) -> Option<i64> {
    let before = rest.0;
    rest.one_of(b" ");
    let half = rest.one_of(b"AaPp");
    if half.is_none() || rest.one_of(b"Mm").is_none() {
        rest.0 = before;
        return (hour < 24).then_some(i64::from(hour));
    }
    let afternoon = matches!(half, Some(b'P' | b'p'));
    let is_hour = (1..=12).contains(&hour);
    is_hour.then(|| i64::from(hour % 12 + if afternoon { 12 } else { 0 }))
}

/// Seconds to the east of UTC, or nothing when the text does not say a zone.
fn read_zone(rest: &mut Rest) -> Option<Option<i64>> {
    if rest.0.is_empty() {
        return Some(None);
    }
    rest.one_of(b" ");
    let sign = rest.one_of(b"Zz+-")?;
    if matches!(sign, b'Z' | b'z') {
        return Some(Some(0));
    }
    let hours = rest.two(18)?;
    rest.one_of(b":");
    let minutes = if rest.0.is_empty() { 0 } else { rest.two(59)? };
    let seconds = hours * 3600 + minutes * 60;
    Some(Some(if sign == b'-' { -seconds } else { seconds }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_as_in_the_calendar() {
        let seconds = |text| {
            let [day_first, _] = WrittenDate::read(text).expect("a date").moments;
            day_first.expect("a day").seconds
        };
        assert_eq!(seconds("1970-01-01"), 0);
        assert_eq!(seconds("1970-01-01 01:00"), 3600);
        assert_eq!(seconds("2024-03-01") - seconds("2024-02-28"), 2 * DAY);
        assert_eq!(seconds("2100-03-01") - seconds("2100-02-28"), DAY);
        assert_eq!(seconds("2026-01-01") - seconds("2025-12-31"), DAY);
        // 400 years always have the same number of days.
        assert_eq!(seconds("2400-01-01") - seconds("2000-01-01"), 146_097 * DAY);
    }
}
