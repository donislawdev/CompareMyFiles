//! Dates and times of a sheet, written as `2026-05-01 12:30`, whatever the format of the cell shows.

use super::number::Written;
use super::styles::Format;

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// Day 0 of both ways to count, seen from 1 January 1970.
const DAY_0: i64 = -25_569;
const DAY_0_OF_1904: i64 = -24_107;
/// Excel took 1900 for a leap year, as an older program did. So this day never was, and all the days
/// before it have a number too small by one.
const NEVER_WAS: i64 = 60;
/// 31 December 9999, where the calendar of Excel ends.
const LAST_DAY: i64 = 2_932_896;

/// Adds the date or time that this number of days is with this format. Nothing when it is none, as 0
/// in a column of dates, which Excel shows as the day before the first one.
pub fn add_moment(number: &Written, format: Format, is_1904: bool, text: &mut String) -> bool {
    let Some(all) = number.milliseconds() else {
        return false;
    };
    let (days, rest) = (all / DAY, all % DAY);
    let is_time = match format {
        Format::Number => return false,
        Format::Elapsed => {
            add_time(all, text);
            return true;
        }
        Format::Time => days == 0,
        Format::Day if days == 0 && rest == 0 && !is_1904 => return false,
        Format::Day => days == 0 && !is_1904,
    };
    if is_time {
        add_time(rest, text);
        return true;
    }
    let day = if is_1904 {
        days + DAY_0_OF_1904
    } else {
        days + DAY_0 + i64::from(days < NEVER_WAS)
    };
    if day > LAST_DAY {
        return false;
    }
    let (year, month, day) = if days == NEVER_WAS && !is_1904 {
        (1900, 2, 29)
    } else {
        calendar(day)
    };
    add_digits(year, 4, text);
    for number in [month, day] {
        text.push('-');
        add_digits(number, 2, text);
    }
    if rest > 0 {
        text.push(' ');
        add_time(rest, text);
    }
    true
}

/// Adds a date that the file has as a text: `2026-05-01T12:30:00`. What is no time without a zone
/// stays as it is.
pub fn add_iso(written: &str, text: &mut String) {
    let (day, time) = match written.split_once('T') {
        Some((day, time)) => (day, time),
        None if written.contains(':') => ("", written),
        // Only a day, which is how it should be.
        None => (written, ""),
    };
    let Some(time) = read_time(time) else {
        text.push_str(written);
        return;
    };
    text.push_str(day);
    if day.is_empty() || time > 0 {
        text.push_str(if day.is_empty() { "" } else { " " });
        add_time(time, text);
    }
}

fn read_time(text: &str) -> Option<i64> {
    let number = |text: &str| {
        let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        text.parse::<i64>()
            .ok()
            .filter(|_| is_number && text.len() < 7)
    };
    let (hours, rest) = text.split_once(':')?;
    let (minutes, seconds) = rest.split_once(':').unwrap_or((rest, "0"));
    let (seconds, fraction) = seconds.split_once('.').unwrap_or((seconds, "0"));
    let fraction = fraction.trim_end_matches('0');
    let thousandths = format!("{fraction:0<3}");
    let thousandths = number(&thousandths).filter(|_| fraction.len() <= 3)?;
    let sixtieth = |text| number(text).filter(|&number| number < 60);
    let (minutes, seconds) = (sixtieth(minutes)?, sixtieth(seconds)?);
    Some(number(hours)? * HOUR + minutes * MINUTE + seconds * SECOND + thousandths)
}

/// Hours and minutes, and the seconds only when there are any.
fn add_time(milliseconds: i64, text: &mut String) {
    let (hours, minutes) = (milliseconds / HOUR, milliseconds % HOUR / MINUTE);
    let (seconds, rest) = (milliseconds % MINUTE / SECOND, milliseconds % SECOND);
    add_digits(hours, 2, text);
    text.push(':');
    add_digits(minutes, 2, text);
    if seconds > 0 || rest > 0 {
        text.push(':');
        add_digits(seconds, 2, text);
    }
    if rest > 0 {
        text.push('.');
        add_digits(rest, 3, text);
    }
}

/// Adds a number, with zeros before it when it has fewer digits than this.
fn add_digits(number: i64, digits: u32, text: &mut String) {
    let mut unit = 10_i64.pow(digits - 1);
    while number / unit > 9 {
        unit *= 10;
    }
    while unit > 0 {
        let digit = u32::try_from(number / unit % 10).unwrap_or_default();
        text.extend(char::from_digit(digit, 10));
        unit /= 10;
    }
}

/// The year, month and day of a day counted from 1 January 1970, not before the year 0.
const fn calendar(day: i64) -> (i64, i64, i64) {
    // Counted from 1 March of the year 0, so that a leap day is the last one of its year.
    let day = day + 719_468;
    let (era, of_era) = (day / 146_097, day % 146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(number: &str, format: Format, is_1904: bool) -> Option<String> {
        let mut text = String::new();
        let number = Written::read(number).expect("a number");
        add_moment(&number, format, is_1904, &mut text).then_some(text)
    }

    #[test]
    fn a_number_of_days_is_a_date() {
        use Format::{Day, Elapsed, Number, Time};
        for (number, format, expected) in [
            ("46143", Day, Some("2026-05-01")),
            ("46143.5", Day, Some("2026-05-01 12:00")),
            ("46143.5", Time, Some("2026-05-01 12:00")),
            ("46143.520844907405", Day, Some("2026-05-01 12:30:01")),
            ("46143.000011574075", Day, Some("2026-05-01 00:00:01")),
            // The rounding reaches the next day.
            ("46142.999999999999", Day, Some("2026-05-01")),
            ("1", Day, Some("1900-01-01")),
            ("59", Day, Some("1900-02-28")),
            ("60", Day, Some("1900-02-29")),
            ("61", Day, Some("1900-03-01")),
            ("2958465", Day, Some("9999-12-31")),
            ("2958466", Day, None),
            ("0", Day, None),
            ("-1", Day, None),
            ("0.5", Day, Some("12:00")),
            ("0", Time, Some("00:00")),
            ("0.33333333333333331", Time, Some("08:00")),
            ("0.0000057870", Time, Some("00:00:00.500")),
            ("1.5", Elapsed, Some("36:00")),
            ("0", Elapsed, Some("00:00")),
            ("5", Elapsed, Some("120:00")),
            ("46143", Number, None),
        ] {
            let text = moment(number, format, false);
            assert_eq!(text.as_deref(), expected, "{number} {format:?}");
        }
        for (number, format, expected) in [
            ("44681", Day, "2026-05-01"),
            ("0", Day, "1904-01-01"),
            ("0.5", Day, "1904-01-01 12:00"),
            ("0.5", Time, "12:00"),
            ("60", Day, "1904-03-01"),
        ] {
            assert_eq!(
                moment(number, format, true).as_deref(),
                Some(expected),
                "{number}"
            );
        }
    }

    #[test]
    fn every_day_follows_the_one_before() {
        let mut before = calendar(DAY_0);
        assert_eq!(before, (1899, 12, 30));
        for day in DAY_0 + 1..=LAST_DAY {
            let next = calendar(day);
            let (year, month, of_month) = before;
            let is_next_day = next == (year, month, of_month + 1) && of_month < 31;
            let is_next_month = next == (year, month + 1, 1) && of_month >= 28;
            let is_next_year = next == (year + 1, 1, 1) && (month, of_month) == (12, 31);
            assert!(
                is_next_day || is_next_month || is_next_year,
                "{before:?} {next:?}"
            );
            before = next;
        }
        assert_eq!(before, (9999, 12, 31));
    }

    #[test]
    fn a_date_can_be_a_text() {
        for (written, expected) in [
            ("2026-05-01T00:00:00", "2026-05-01"),
            ("2026-05-01", "2026-05-01"),
            ("2026-05-01T12:30:00.000", "2026-05-01 12:30"),
            ("2026-05-01T12:30:05.25", "2026-05-01 12:30:05.250"),
            ("12:30:00", "12:30"),
            ("2026-05-01T12:30:00Z", "2026-05-01T12:30:00Z"),
            ("2026-05-01T12:30:00.1234567", "2026-05-01T12:30:00.1234567"),
            ("2026-05-01T12:99", "2026-05-01T12:99"),
            ("T", "T"),
            ("", ""),
            ("soon", "soon"),
        ] {
            let mut text = String::new();
            add_iso(written, &mut text);
            assert_eq!(text, expected, "{written}");
        }
    }
}
