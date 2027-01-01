use super::*;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::ToString;

fn read(text: &str) -> Option<Value> {
    Value::read(Cell::written(text))
}

fn ways(one: &str, other: &str) -> Ways {
    super::ways(Cell::written(one), Cell::written(other))
}

/// The number or date this text is in both notations, written in a way that is easy to compare.
fn is_one(first: &str, second: &str) -> [[bool; 2]; 2] {
    let ways = ways(first, second);
    NOTATIONS.map(|a| NOTATIONS.map(|b| ways.has(a, b)))
}

const ALL: [[bool; 2]; 2] = [[true; 2]; 2];
const NONE: [[bool; 2]; 2] = [[false; 2]; 2];

#[test]
fn a_number_is_the_same_however_it_is_written() {
    // Clear without looking at the column.
    for text in [
        "1234567",
        "1 234 567",
        "1\u{A0}234\u{A0}567",
        "1\u{202F}234\u{202F}567",
        "1'234'567",
        "1\u{2019}234\u{2019}567",
        "+1234567",
        " 1234567 ",
        "1234567 z\u{142}",
        "PLN 1 234 567",
        "$1234567",
        "123456700%",
        "1234567.",
    ] {
        let expected = if text.ends_with('.') { NONE } else { ALL };
        assert_eq!(is_one("1234567", text), expected, "{text}");
    }
    for text in [
        "-120",
        "(120)",
        "120-",
        "\u{2212}120",
        "-$120",
        "$-120",
        "($120)",
        "-120 \u{20AC}",
    ] {
        assert_eq!(is_one("-120", text), ALL, "{text}");
        assert_eq!(is_one("120", text), NONE, "{text}");
    }
    assert_eq!(is_one("0", "-0"), ALL);
    assert_eq!(is_one("1500000", "1.5E+06"), [[true, false]; 2]);
    assert_eq!(is_one("1500000", "1,5E+06"), [[false, true]; 2]);
    assert_eq!(is_one("0.05", "5%"), [[true; 2], [false; 2]]);
}

#[test]
fn a_separator_has_the_meaning_the_notation_gives_it() {
    let point = [[true, false]; 2];
    let comma = [[false, true]; 2];
    for (plain, text, expected) in [
        ("1234", "1,234", point),
        ("1234", "1.234", comma),
        ("1234567", "1,234,567", point),
        ("1234567", "1.234.567", comma),
        ("1234", "1 234,00", comma),
        ("1234", "1.234,00", comma),
        ("1234", "1,234.00", point),
        ("1234", "1234.0", point),
        ("0", "0,000", comma),
    ] {
        assert_eq!(is_one(plain, text), expected, "{text}");
    }
    // Both are open here: either the signs differ or one of the values does.
    assert_eq!(is_one("1.234", "1,234"), [[false, true], [true, false]]);
    assert_eq!(is_one("1.234", "1.234"), [[true, false], [false, true]]);
}

#[test]
fn a_code_is_not_a_number() {
    for text in [
        "007",
        "1E5",
        "00-123",
        "1.2.3",
        "12,34,567",
        "1,23",
        "1 23",
        "1,234 567",
        "0,123.5",
        "1.234,5.6",
        "12.345.67",
        "5 kg",
        "A12",
        "1/2",
        "12:30",
        "1--",
        "--1",
        "(-5)",
        "5% z\u{142}",
        "1.234E",
        "1E+1000",
        "5 z\u{142} \u{20AC}",
        "01,5",
        "1.5e",
        "",
        " ",
        "-",
        ".",
        "%",
        "$",
    ] {
        let is_number = |notation| {
            read(text).is_some_and(|v| v.kind() == ValueKind::Number && v.fits(notation))
        };
        // `1,23` is a number with a decimal comma, and nothing else.
        let expected = [false, text == "1,23"];
        assert_eq!(NOTATIONS.map(is_number), expected, "{text}");
    }
}

#[test]
fn noise_after_fifteen_digits_is_no_difference_and_a_lost_digit_is() {
    let same = |one: &str, other: &str| {
        let found = ways(one, other);
        assert_eq!(found, ways(other, one), "{one} and {other}");
        found.has(0, 0)
    };
    assert!(same("0.30000000000000004", "0.3"));
    assert!(same("0.7999999999999999", "0.8"));
    assert!(same("1234567.8900000001", "1234567.89"));
    // Excel keeps 15 digits of an account number and writes zeros after them.
    assert!(!same("12345678901234567", "12345678901234500"));
    assert!(!same("12345678901234567", "1.2345678901234567E+15"));
    assert!(same("12345678901234567", "12 345 678 901 234 567"));
    // Two long numbers that differ are different, wherever the difference is.
    assert!(!same("0.12345678901234567", "0.12345678901234568"));
    // Too long to be read. The text still tells that it is a number.
    let long = "0.".to_owned() + &"3".repeat(40);
    assert!(!same(&long, "0.333333333333333"));
    assert!(read(&long).is_some_and(|value| value.fits(0) && !value.is_unclear()));
}

/// Every length a number can have here, with every count of digits that are left.
#[test]
fn any_count_of_last_digits_can_become_zeros() {
    const LONG: &str = "73918264551917364829115637482911564738";
    let is_cut = |long: &str, short: &str| {
        let [long, short] = [long, short].map(|text| read(text).expect("a number"));
        long.is_cut(0, &short, 0)
    };
    for digits in 2..=LONG.len() {
        let long = &LONG[..digits];
        for kept in 1..digits {
            let (begin, rest) = long.split_at(kept);
            let begin = begin.parse::<u128>().expect("digits");
            let short = |more: u128| {
                let left = (begin + more).to_string();
                let sign = if kept > 1 { "." } else { "" };
                format!("{}{sign}{}E+{}", &left[..1], &left[1..], digits - 1)
            };
            let is_rounded_up = rest.as_bytes()[0] >= b'5';
            assert!(is_cut(long, &short(0)), "{long} {}", short(0));
            assert_eq!(
                is_cut(long, &short(1)),
                is_rounded_up,
                "{long} {}",
                short(1)
            );
            assert!(!is_cut(long, &short(2)), "{long} {}", short(2));
            assert!(!is_cut(&format!("-{long}"), &short(0)), "{long}");
        }
    }
    // One digit more, and the number is too long to say anything about it.
    assert!(!is_cut(&format!("{LONG}1"), "7.3918E+38"));
}

#[test]
fn money_belongs_to_the_number() {
    assert_eq!(is_one("5 z\u{142}", "PLN 5"), ALL);
    assert_eq!(is_one("5 EUR", "5 eur"), ALL);
    let currency = |text| read(text).and_then(|value| value.currency());
    assert_ne!(currency("5 z\u{142}"), currency("5 \u{20AC}"));
    assert_eq!(currency("5"), None);
}

#[test]
fn a_date_is_the_same_however_it_is_written() {
    for text in [
        "2026-04-03",
        "2026-4-3",
        "2026/04/03",
        "2026-04-03 00:00",
        "2026-04-03T00:00:00",
        "2026-04-03 00:00:00.000",
        "4/3/2026 12:00 AM",
        "3.04.2026",
    ] {
        let ways = ways("2026-04-03", text);
        let day_first = !text.starts_with('4');
        assert!(ways.has(0, usize::from(!day_first)), "{text}");
    }
    assert_eq!(is_one("2026-04-03", "03/04/2026"), [[true, false]; 2]);
    assert_eq!(is_one("2026-04-25", "25-04-2026"), [[true, false]; 2]);
    assert_eq!(is_one("2026-04-25", "04/25/2026"), [[false, true]; 2]);
    // Dots always mean the day first, and the same day and month say nothing.
    assert_eq!(is_one("2026-04-03", "04.03.2026"), NONE);
    assert_eq!(is_one("2026-04-04", "04/04/2026"), ALL);
}

#[test]
fn a_time_belongs_to_the_date() {
    let same = |one: &str, other: &str| !ways(one, other).is_empty();
    assert!(same("2026-04-03 15:30", "2026-04-03T15:30:00.0"));
    assert!(same("2026-04-03 15:30", "2026-04-03 3:30 pm"));
    assert!(!same("2026-04-03 15:30", "2026-04-03"));
    assert!(same("2026-04-03T10:00:00Z", "2026-04-03 12:00:00 +02:00"));
    assert!(same("2026-04-03T00:30:00+0100", "2026-04-02T23:30:00Z"));
    // Without a zone nobody knows which moment it is.
    assert!(!same("2026-04-03T10:00:00Z", "2026-04-03 10:00:00"));
}

#[test]
fn a_time_can_stand_alone() {
    let same = |one: &str, other: &str| !ways(one, other).is_empty();
    for text in ["15:30:00", "3:30 PM", "15:30:00.000", "03:30pm"] {
        assert_eq!(is_one("15:30", text), ALL, "{text}");
    }
    assert!(same("8:05", "08:05"));
    assert!(same("36:15", "36:15:00"));
    assert!(same("100000:00", "100000:00:00"));
    for (one, other) in [
        ("15:30", "3:30"),
        ("15:30", "1970-01-01 15:30"),
        ("36:15", "12:15"),
        ("36:15", "1970-01-02 12:15"),
        ("10:00", "10"),
    ] {
        assert!(!same(one, other), "{one} and {other}");
    }
    for text in [
        "007:15",
        "15:3",
        "15:60",
        "15:30:60",
        "10:00Z",
        "10:00+02:00",
        "36:15 PM",
        "1:2:3",
        ":30",
        "15:",
        "-1:30",
        "1234567:00",
        "192:168:10",
    ] {
        assert!(read(text).is_none(), "{text}");
    }
}

#[test]
fn a_number_of_a_sheet_is_the_same_in_every_column() {
    let sheet = |text| {
        Value::read(Cell {
            text,
            kind: CellKind::Number,
        })
    };
    let number = sheet("1.234").expect("a number");
    assert!(!number.is_unclear());
    let with = |text| {
        let other = read(text).expect("a number");
        [0, 1].map(|way| [0, 1].map(|of_sheet| number.ways(&other).has(of_sheet, way)))
    };
    // The other file has a point in the first case and a comma in the second one.
    assert_eq!(with("1.234"), [[true; 2], [false; 2]]);
    assert_eq!(with("1,234"), [[false; 2], [true; 2]]);
    assert_eq!(number.decimals(), [3; 2]);
    for text in ["1234", "-0.5", "1.5E-7", "1e+300", "0"] {
        assert!(
            sheet(text).is_some_and(|value| value.fits(0) && value.fits(1)),
            "{text}"
        );
    }
    for kind in [CellKind::Logical, CellKind::Error, CellKind::Formula] {
        assert!(Value::read(Cell { text: "5", kind }).is_none());
    }
}

#[test]
fn what_is_not_in_the_calendar_is_not_a_date() {
    let is_date = |text| read(text).is_some_and(|v| v.kind() == ValueKind::Date);
    for text in [
        "2024-02-29",
        "2000-02-29",
        "0001-01-01",
        "9999-12-31",
        "31/12/2026",
    ] {
        assert!(is_date(text), "{text}");
    }
    for text in [
        "2026-02-29",
        "1900-02-29",
        "0000-00-00",
        "2026-13-01",
        "31/04/2026",
        "13/13/2026",
        "2026-04",
        "3/4/26",
        "2026-04-03 24:00",
        "2026-04-03 10",
        "2026-04-03 10:60",
        "2026-04-03 13:00 PM",
        "2026-04/03",
        "2026-04-03x",
        "2026-04-03 10:00 +25:00",
        "123-04-03",
        "2026-04-031",
        "2026-04-03 ",
        "2026-04-03T",
    ] {
        // Outer spaces are not a part of a value.
        assert_eq!(is_date(text), text.ends_with(' '), "{text}");
    }
}
