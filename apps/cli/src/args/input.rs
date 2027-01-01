//! What the person says about how the files are written, and about what counts as the same.

use std::mem;

use compare_engine::{
    Allowed, CompareSpec, DateOrder, DecimalSign, Distance, Encoding, Header, InputSpec, Notation,
    RowsBy, can_separate,
};

use super::{
    DATES, DECIMAL, EMPTY, HEADER_ROW, IGNORE_CASE, IGNORE_COLUMN, IGNORE_ZEROS, IN_ORDER, ITEMS,
    KEY, Mistake, SAME_COLUMN, SEPARATOR, SHEET, TOLERANCE,
};

/// Signs that are hard to type, or that a terminal takes for itself.
pub const SIGNS: [(&str, u8); 5] = [
    ("comma", b','),
    ("semicolon", b';'),
    ("tab", b'\t'),
    ("pipe", b'|'),
    ("space", b' '),
];

/// In place of a line, for a file without names of columns.
pub const NO_HEADER: &str = "none";

/// A part of the items of two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    First,
    Second,
    Both,
    Repeated,
}

pub const GROUPS: [(&str, Group); 4] = [
    ("first", Group::First),
    ("second", Group::Second),
    ("both", Group::Both),
    ("repeated", Group::Repeated),
];

pub fn group(items: &mut Option<Group>, given: String) -> Result<(), Mistake> {
    let option = ITEMS;
    let Some((_, group)) = GROUPS.iter().find(|(name, _)| *name == given) else {
        return Err(Mistake::WrongValue { option, given });
    };
    match items.replace(*group) {
        Some(_) => Err(Mistake::Twice { option }),
        None => Ok(()),
    }
}

/// Takes `VALUE` for both files, and `first=VALUE` or `second=VALUE` for one of them.
pub fn set(
    inputs: &mut [InputSpec; 2],
    notation: &mut Notation,
    option: &'static str,
    given: &str,
) -> Result<(), Mistake> {
    let (files, value) = match given.split_once('=') {
        Some(("first", value)) => (0..1, value),
        Some(("second", value)) => (1..2, value),
        _ => (0..2, given),
    };
    let wrong = || Mistake::WrongValue {
        option,
        given: value.to_owned(),
    };
    for file in files {
        let was_given = match option {
            SEPARATOR => {
                let sign = separator(value).ok_or_else(wrong)?;
                inputs[file].separator.replace(sign).is_some()
            }
            DECIMAL => {
                let sign = decimal(value).ok_or_else(wrong)?;
                notation.decimal[file].replace(sign).is_some()
            }
            DATES => {
                let order = date_order(value).ok_or_else(wrong)?;
                notation.dates[file].replace(order).is_some()
            }
            SHEET => {
                // The tab of a sheet always has a name on it.
                let name = (!value.trim().is_empty()).then(|| value.to_owned());
                let name = name.ok_or_else(wrong)?;
                inputs[file].sheet.replace(name).is_some()
            }
            HEADER_ROW => {
                let header = header(value).ok_or_else(wrong)?;
                mem::replace(&mut inputs[file].header, header) != Header::First
            }
            _ => {
                let encoding = Encoding::named(value).ok_or_else(wrong)?;
                inputs[file].encoding.replace(encoding).is_some()
            }
        };
        if was_given {
            return Err(Mistake::Twice { option });
        }
    }
    Ok(())
}

/// Differences that count as the same value.
pub fn allow(allowed: &mut Allowed, option: &'static str, given: String) -> Result<(), Mistake> {
    if option == EMPTY {
        // A cell with nothing in it is empty without being told.
        if given.trim().is_empty() {
            return Err(Mistake::WrongValue { option, given });
        }
        allowed.empty_words.push(given);
        return Ok(());
    }
    let Some(distance) = Distance::read(&given) else {
        return Err(Mistake::WrongValue { option, given });
    };
    match allowed.distance.replace(distance) {
        Some(_) => Err(Mistake::Twice { option }),
        None => Ok(()),
    }
}

/// With `--exact` only the same text is the same value, so everything that says otherwise is a
/// mistake.
pub fn not_with_exact(spec: &CompareSpec) -> Vec<Mistake> {
    let (notation, allowed) = (&spec.notation, &spec.allowed);
    let given = [
        (IGNORE_CASE, allowed.case),
        (IGNORE_ZEROS, allowed.zeros),
        (TOLERANCE, allowed.distance.is_some()),
        (EMPTY, !allowed.empty_words.is_empty()),
        (DECIMAL, notation.decimal != [None; 2]),
        (DATES, notation.dates != [None; 2]),
    ];
    let wrong = given
        .into_iter()
        .filter(|(_, is_given)| *is_given && notation.exact);
    wrong
        .map(|(option, _)| Mistake::NotWithExact { option })
        .collect()
}

/// A list has no columns to name, and every line of it is one item.
pub fn not_with_list(spec: &CompareSpec, inputs: &[InputSpec; 2]) -> Vec<Mistake> {
    let is_list = inputs.iter().any(|input| input.is_list);
    let given = [
        (KEY, !spec.rows.key().is_empty()),
        (IN_ORDER, spec.rows == RowsBy::Order),
        (SAME_COLUMN, !spec.same_columns.is_empty()),
        (IGNORE_COLUMN, !spec.ignored_columns.is_empty()),
        (HEADER_ROW, inputs.iter().any(|i| i.header != Header::First)),
        (TOLERANCE, spec.allowed.distance.is_some()),
        (EMPTY, !spec.allowed.empty_words.is_empty()),
        (SEPARATOR, inputs.iter().any(|i| i.separator.is_some())),
    ];
    let wrong = given
        .into_iter()
        .filter(|(_, is_given)| *is_given && is_list);
    wrong
        .map(|(option, _)| Mistake::NotWithList { option })
        .collect()
}

fn decimal(value: &str) -> Option<DecimalSign> {
    match value {
        "point" | "." => Some(DecimalSign::Point),
        "comma" | "," => Some(DecimalSign::Comma),
        _ => None,
    }
}

fn date_order(value: &str) -> Option<DateOrder> {
    match value {
        "day-first" => Some(DateOrder::DayFirst),
        "month-first" => Some(DateOrder::MonthFirst),
        _ => None,
    }
}

/// A number of a line, or the word for a file without names of columns.
fn header(value: &str) -> Option<Header> {
    if value == NO_HEADER {
        return Some(Header::Absent);
    }
    // A number can also be read from `+4`, and nobody writes a line this way.
    let is_plain = value.bytes().all(|byte| byte.is_ascii_digit());
    let line = value.parse().ok().filter(|&line| is_plain && line > 0);
    line.map(Header::In)
}

fn separator(value: &str) -> Option<u8> {
    let named = SIGNS.iter().find(|(name, _)| *name == value);
    match (named, value.as_bytes()) {
        (Some((_, sign)), _) => Some(*sign),
        // This is how many other programs want it.
        (None, b"\\t") => Some(b'\t'),
        (None, &[sign]) if can_separate(sign) => Some(sign),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::ENCODING;

    #[test]
    fn a_value_is_for_both_files_or_for_one() {
        let mut inputs = <[InputSpec; 2]>::default();
        let mut notation = Notation::default();
        let mut set = |inputs: &mut _, option, given| set(inputs, &mut notation, option, given);
        assert_eq!(set(&mut inputs, SEPARATOR, "first=semicolon"), Ok(()));
        assert_eq!(set(&mut inputs, SEPARATOR, "second=="), Ok(()));
        assert_eq!(
            inputs.each_ref().map(|input| input.separator),
            [Some(b';'), Some(b'=')]
        );
        assert_eq!(set(&mut inputs, ENCODING, "cp1250"), Ok(()));
        assert_eq!(inputs[0].encoding, inputs[1].encoding);
        assert_eq!(inputs[0].encoding, Encoding::named("windows-1250"));
        let twice = Err(Mistake::Twice { option: ENCODING });
        assert_eq!(set(&mut inputs, ENCODING, "second=utf-8"), twice);
        assert_eq!(set(&mut inputs, DATES, "second=month-first"), Ok(()));
        assert_eq!(set(&mut inputs, DECIMAL, ","), Ok(()));
        let twice = Err(Mistake::Twice { option: DECIMAL });
        assert_eq!(set(&mut inputs, DECIMAL, "first=comma"), twice);
        assert_eq!(set(&mut inputs, SHEET, "second=Sales, May"), Ok(()));
        assert_eq!(set(&mut inputs, SHEET, "first=a=b"), Ok(()));
        let sheets = inputs.each_ref().map(|input| input.sheet.as_deref());
        assert_eq!(sheets, [Some("a=b"), Some("Sales, May")]);
        for (option, given) in [
            (DATES, "first=dmy"),
            (DECIMAL, ";"),
            (DATES, ""),
            (SHEET, " "),
            (SHEET, "first="),
        ] {
            let answer = set(&mut inputs, option, given);
            assert!(matches!(answer, Err(Mistake::WrongValue { .. })), "{given}");
        }
        assert_eq!(notation.dates, [None, Some(DateOrder::MonthFirst)]);
        assert_eq!(notation.decimal, [Some(DecimalSign::Comma); 2]);
    }

    #[test]
    fn a_header_is_a_line_or_nowhere() {
        for (value, expected) in [
            ("1", Some(Header::In(1))),
            ("0040", Some(Header::In(40))),
            ("4294967295", Some(Header::In(u32::MAX))),
            ("none", Some(Header::Absent)),
        ] {
            assert_eq!(header(value), expected, "{value:?}");
        }
        for value in ["", "0", "-1", "+4", "4294967296", "1.5", "None", "Id", " 4"] {
            assert_eq!(header(value), None, "{value:?}");
        }
    }

    #[test]
    fn what_cannot_separate_is_refused() {
        for (value, sign) in [("\\t", b'\t'), ("\t", b'\t'), ("|", b'|'), ("tab", b'\t')] {
            assert_eq!(separator(value), Some(sign), "{value:?}");
        }
        for value in ["", "x", "5", "\"", "\n", ";;", "Tab key", "\u{A6}"] {
            assert_eq!(separator(value), None, "{value:?}");
        }
    }
}
