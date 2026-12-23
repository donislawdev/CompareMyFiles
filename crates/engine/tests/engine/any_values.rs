//! Random numbers and dates, written the way somebody who knows the truth writes them.

use compare_engine::Notation;
use proptest::prelude::*;

use crate::reasons::all_causes;
use crate::values::{COMMA, DAY, MONTH, POINT, said, states};

/// A value and the ways to write it. A number is counted in thousandths, and a date in days.
#[derive(Debug, Clone, Copy)]
struct Written {
    value: u32,
    style: u8,
}

fn number(Written { value, style }: Written, comma: bool) -> String {
    let (sign, other) = if comma { (',', '.') } else { ('.', ',') };
    let (whole, fraction) = (value / 1000, format!("{:03}", value % 1000));
    let fraction = match style % 3 {
        0 => fraction.trim_end_matches('0'),
        _ => &fraction,
    };
    let group =
        [String::new(), other.to_string(), " ".to_owned()][usize::from(style / 3 % 3)].clone();
    let whole = match whole {
        1000.. => format!("{}{group}{:03}", whole / 1000, whole % 1000),
        _ => whole.to_string(),
    };
    if fraction.is_empty() {
        whole
    } else {
        format!("{whole}{sign}{fraction}")
    }
}

fn date(Written { value, style }: Written, month_first: bool) -> String {
    let (month, day) = (value / 28 % 12 + 1, value % 28 + 1);
    match (style % 3, month_first) {
        (0, _) => format!("2026-{month:02}-{day:02}"),
        (1, false) => format!("{day}/{month}/2026"),
        (1, true) => format!("{month}/{day}/2026"),
        (_, false) => format!("{day:02}/{month:02}/2026"),
        (_, true) => format!("{month:02}/{day:02}/2026"),
    }
}

/// Rows of both files: the same value written in two ways, or two values.
fn some_rows() -> impl Strategy<Value = Vec<[Written; 2]>> {
    let value = prop_oneof![
        0..3000u32,
        (0..3000u32).prop_map(|whole| whole * 1000),
        0..3_000_000u32
    ];
    let row = (value.clone(), value, any::<[u8; 2]>(), 0..4u8);
    let row = row.prop_map(|(value, other, [style, other_style], fate)| {
        let second = if fate == 0 { other } else { value };
        [
            Written { value, style },
            Written {
                value: second,
                style: other_style,
            },
        ]
    });
    proptest::collection::vec(row, 1..12)
}

/// What a person who knows how the files were written would say.
fn truth(rows: &[[Written; 2]], texts: &[Vec<String>; 2], dates: bool) -> String {
    let meaning = |value: u32| if dates { value % (28 * 12) } else { value };
    let state = |(row, [one, other]): (usize, &[Written; 2])| {
        if meaning(one.value) != meaning(other.value) {
            'x'
        } else if texts[0][row] == texts[1][row] {
            '='
        } else {
            '~'
        }
    };
    rows.iter().enumerate().map(state).collect()
}

proptest! {
    /// Whoever says how the files are written gets the true answer. Without that the program
    /// gives the true answer or asks. The one exception is a text that looks the same in both
    /// files and means two things, when nothing else shows that they are written differently.
    #[test]
    fn the_answer_is_true_or_a_question(rows in some_rows(), notations in any::<[bool; 2]>(), dates: bool) {
        let write = |side: usize| -> Vec<String> {
            let one = |row: &[Written; 2]| {
                if dates { date(row[side], notations[side]) } else { number(row[side], notations[side]) }
            };
            rows.iter().map(one).collect()
        };
        let texts = [write(0), write(1)];
        let [first, second] = texts.each_ref().map(|texts| {
            texts.iter().map(String::as_str).collect::<Vec<&str>>()
        });
        let expected = truth(&rows, &texts, dates);
        let told = Notation {
            exact: false,
            decimal: notations.map(|comma| if comma { COMMA } else { POINT }),
            dates: notations.map(|month| if month { MONTH } else { DAY }),
        };
        prop_assert_eq!(states(&first, &second, told), expected.clone(), "{:?}", texts);
        let is_deceptive = |(row, state): (usize, char)| {
            state == 'x' && matches!(&*said(&[first[row]], &[second[row]]), "=" | "~")
        };
        if !expected.chars().enumerate().any(is_deceptive) {
            let found = said(&first, &second);
            prop_assert!(found == expected || found == "?", "{} for {:?}", found, texts);
        }
    }

    /// Any text is an answer or a question, and the files can be given in the other order.
    #[test]
    fn any_texts_can_be_read(rows in proptest::collection::vec(["[0-9.,' /:TZ+()%eE$z\u{142}-]{0,12}", "[0-9.,]{0,30}"], 1..6)) {
        let [first, second] = [0, 1].map(|side| {
            rows.iter().map(|row| row[side].as_str()).collect::<Vec<&str>>()
        });
        prop_assert_eq!(said(&first, &second), said(&second, &first));
        prop_assert_eq!(said(&first, &first), "=".repeat(first.len()));
    }
    /// Texts with signs that are easy to mix up. Each difference has one cause, and with the files
    /// the other way round it has the same one.
    #[test]
    fn any_difference_has_its_cause(rows in proptest::collection::vec(["[aAz\u{430}\u{A0}\u{200B}'\u{2019}0 \u{E9}\u{301}?\u{142}\u{B3}\u{C3}\n-]{0,6}", "[aAz\u{430}\u{A0} 0\u{E9}?\u{B3}NULul-]{0,6}"], 1..6)) {
        let [first, second] = [0, 1].map(|side| {
            rows.iter().map(|row| row[side].as_str()).collect::<Vec<&str>>()
        });
        prop_assert_eq!(said(&first, &second), said(&second, &first));
        prop_assert_eq!(all_causes(&first, &second, false), all_causes(&second, &first, true));
    }
}
