//! Why values differ, as the engine names it.

use compare_engine::{
    Allowed, CompareSpec, Detail, Distance, Notation, Outcome, Reasons, RowState, Side,
};

use crate::values::compare;

/// One cause as `x3 Rounded>`: changed, in three rows, and it shows in the second file. With `~`
/// it is only written differently.
pub fn short(state: RowState, rows: u64, reasons: Reasons) -> String {
    let names = reasons.iter().map(|(reason, shown)| {
        let sides = [("<", shown[0]), (">", shown[1])];
        let one_side = shown[0] != shown[1];
        let sides = sides.iter().filter(|(_, is)| *is && one_side);
        format!(
            "{reason:?}{}",
            sides.map(|(sign, _)| *sign).collect::<String>()
        )
    });
    let sign = if state == RowState::Changed { 'x' } else { '~' };
    format!("{sign}{rows} {}", names.collect::<Vec<_>>().join("+"))
}

fn outcome(first: &[&str], second: &[&str], allowed: Allowed) -> Outcome {
    let spec = CompareSpec {
        allowed,
        ..CompareSpec::default()
    };
    compare(first, second, spec).expect("a result")
}

pub fn list(outcome: &Outcome) -> String {
    let causes = outcome.differences.causes.iter();
    let all = causes.map(|cause| short(cause.state, cause.rows, cause.reasons));
    all.collect::<Vec<_>>().join(", ")
}

fn causes(first: &[&str], second: &[&str]) -> String {
    list(&outcome(first, second, Allowed::default()))
}

/// The causes in the order of the alphabet. `is_turned` says that the files are given the other way
/// round, and that the causes are wanted as if they were not.
pub fn all_causes(first: &[&str], second: &[&str], is_turned: bool) -> Vec<String> {
    let turn = |sign| match sign {
        '<' if is_turned => '>',
        '>' if is_turned => '<',
        other => other,
    };
    let said: String = causes(first, second).chars().map(turn).collect();
    let mut all: Vec<String> = said.split(", ").map(str::to_owned).collect();
    all.sort_unstable();
    all
}

/// The cause of one pair of values, which is the same with the files the other way round.
fn cause(first: &str, second: &str) -> String {
    let [found, other_way] = [(first, second, false), (second, first, true)]
        .map(|(first, second, is_turned)| all_causes(&[first], &[second], is_turned));
    assert_eq!(found, other_way, "{first:?} {second:?}");
    found.join(", ")
}

#[test]
fn a_text_can_be_the_same_and_only_written_differently() {
    for (first, second, expected) in [
        ("Anna", "Anna ", "EdgeSpace>"),
        ("Anna", "\t Anna", "EdgeSpace>"),
        ("Anna", "Anna\u{A0}", "EdgeSpace>"),
        ("", "  ", "EdgeSpace>"),
        ("Anna Nowak", "Anna  Nowak", "DoubleSpace>"),
        ("Anna Nowak", "Anna\u{A0}Nowak", "SpecialSpace>"),
        ("Anna Nowak", "Anna\tNowak", "SpecialSpace>"),
        ("Main St\nLeeds", "Main St Leeds", "LineBreak<"),
        ("Main St\nLeeds", "Main St\r\nLeeds", "LineBreak"),
        ("Anna", "An\u{200B}na", "Invisible>"),
        ("Anna", "\u{FEFF}Anna", "Invisible>"),
        (
            "\u{142}\u{F3}d\u{17A}",
            "\u{142}o\u{301}dz\u{301}",
            "Composition>",
        ),
        ("5' 3\"", "5\u{2019} 3\u{201D}", "Typography>"),
        ("a-b", "a\u{2013}b", "Typography>"),
        // Two of them together, and nothing that is not needed.
        ("Anna Nowak", " Anna\u{A0}Nowak", "EdgeSpace+SpecialSpace>"),
        ("Anna Nowak ", "Anna\u{A0}Nowak", "EdgeSpace<+SpecialSpace>"),
    ] {
        let expected = expected.replace("EdgeSpace+Special", "EdgeSpace>+Special");
        assert_eq!(cause(first, second), format!("~1 {expected}"), "{second:?}");
    }
}

#[test]
fn a_text_can_be_another_one_for_a_reason() {
    for (first, second, expected) in [
        ("Anna", "ANNA", "Case"),
        ("STRASSE", "Stra\u{DF}e", "Case"),
        (
            "\u{3A3}\u{39F}\u{3A6}\u{39F}\u{3A3}",
            "\u{3C3}\u{3BF}\u{3C6}\u{3BF}\u{3C2}",
            "Case",
        ),
        ("007", "7", "LeadingZeros<"),
        ("0501 234", "501 234", "LeadingZeros<"),
        ("Kod", "K\u{43E}d", "Lookalike>"),
        ("", "Anna", "Missing<"),
        ("\u{A0}", "5", "Missing<"),
        ("NULL", "", "EmptyWord<"),
        ("N/A", "-", "EmptyWord"),
        ("0000-00-00", "", "EmptyWord<"),
        (
            "Za\u{17C}\u{F3}\u{142}\u{107}",
            "Za\u{C5}\u{BC}\u{C3}\u{B3}\u{C5}\u{201A}\u{C4}\u{2021}",
            "Damaged>",
        ),
        ("ksi\u{105}\u{17C}ka", "ksi\u{B9}\u{BF}ka", "Damaged>"),
        ("Za\u{17C}\u{F3}\u{142}\u{107}", "Za???c", "Other"),
        ("Za\u{17C}\u{F3}\u{142}\u{107}", "Za????", "Damaged>"),
        (
            "Za\u{17C}\u{F3}\u{142}",
            "Za\u{FFFD}\u{FFFD}\u{FFFD}",
            "Damaged>",
        ),
        ("Anna", "Hanna", "Other"),
        ("Anna", "Anna?", "Other"),
        ("NULL", "Anna", "Other"),
        ("\u{142}", "\u{105}", "Other"),
        // More than one reason, and only those that are needed.
        ("Anna Nowak", "ANNA NOWAK ", "EdgeSpace>+Case"),
        ("007 ", "7", "EdgeSpace<+LeadingZeros<"),
    ] {
        assert_eq!(
            cause(first, second),
            format!("x1 {expected}"),
            "{first:?} {second:?}"
        );
    }
}

#[test]
fn a_space_in_a_number_is_named_and_not_called_a_number() {
    assert_eq!(cause("12", "12 "), "~1 EdgeSpace>");
    assert_eq!(cause("1 234", "1\u{A0}234"), "~1 SpecialSpace>");
    assert_eq!(cause("-5", "\u{2212}5"), "~1 Typography>");
    assert_eq!(cause("1234", "1\u{A0}234"), "~1 Number");
    assert_eq!(cause("5", "5.00"), "~1 Number");
    assert_eq!(cause("3.4.2026", "2026-04-03"), "~1 Date");
    // A sign that nobody sees does not make a column of numbers a text.
    assert_eq!(
        causes(&["1.50", "2"], &["1.5", "\u{FEFF}2"]),
        "~1 Invisible>, ~1 Number"
    );
}

/// `20` is `19.99` rounded only where nothing in its column has decimals.
#[test]
fn rounding_is_named_only_when_the_whole_column_is_rounded() {
    let exact = ["19.987", "20.004", "5.5"];
    assert_eq!(
        causes(&exact, &["19.99", "20.00", "5.50"]),
        "x2 Rounded>, ~1 Number"
    );
    assert_eq!(causes(&exact, &["19.99", "20", "5.5"]), "x2 Rounded>");
    assert_eq!(causes(&["19.99", "7.2"], &["20", "7.2"]), "x1 Other");
    assert_eq!(causes(&["19.99", "7.2"], &["20", "7"]), "x2 Rounded>");
    assert_eq!(causes(&["19.99"], &["20.00"]), "x1 Other");
    assert_eq!(causes(&["19.987"], &["19.98"]), "x1 Other");
    // Here a point can also stand between thousands, and a distance alone would bring a question.
    let found = outcome(&["4.321", "4.287"], &["4.32", "4.29"], Allowed::default());
    assert_eq!(list(&found), "x2 Rounded>");
    assert_eq!(found.differences.causes[0].detail, Detail::None);
    let found = outcome(&exact, &["19.99", "20.00", "5.50"], Allowed::default());
    let Detail::Distance(distance) = found.differences.causes[0].detail else {
        panic!("{:?}", found.differences.causes);
    };
    assert_eq!(distance.to_string(), "0.005");
    // What the program offers does what it says.
    let allowed = Allowed {
        distance: Some(distance),
        ..Allowed::default()
    };
    let found = outcome(&exact, &["19.99", "20.00", "5.50"], allowed);
    assert_eq!(list(&found), "~2 Tolerance, ~1 Number");
}

#[test]
fn a_long_number_that_lost_its_end_is_named() {
    let long = "12345678901234567";
    assert_eq!(cause(long, "12345678901234500"), "x1 LostDigits>");
    assert_eq!(cause(long, "1.23456789012346E+16"), "x1 LostDigits>");
    assert_eq!(cause(long, "1.23457E+16"), "x1 LostDigits>");
    assert_eq!(cause(long, "1.23456E+16"), "x1 LostDigits>");
    assert_eq!(cause(long, "1.23467E+16"), "x1 Other");
    assert_eq!(cause(long, "12345678901234568"), "x1 Other");
    // Two digits that changed places leave a zero at the end as well.
    assert_eq!(cause("6243030000000001", "6243030000000010"), "x1 Other");
    assert_eq!(cause("-12345678901234567", "12345678901234500"), "x1 Other");
    assert_eq!(cause("1234", "1200"), "x1 Other");
}

#[test]
fn a_text_is_cut_off_only_where_all_texts_end() {
    let long = ["A longer name", "Another name", "Short"];
    assert_eq!(
        causes(&long, &["A longe", "Another", "Short"]),
        "x2 CutOff>"
    );
    // Once is a chance, and so is a length that a longer text has as well.
    assert_eq!(
        causes(&long, &["A longe", "Another name", "Short"]),
        "x1 Other"
    );
    assert_eq!(
        causes(&long, &["A longe", "Another", "Not so short"]),
        "x3 Other"
    );
    assert_eq!(
        causes(&["Anna Maria", "Ewa Anna"], &["Anna", "Ewa"]),
        "x2 Other"
    );
}

/// Codes of two letters all end after two letters, and nobody cut them off.
#[test]
fn a_text_that_got_something_added_was_not_cut_off() {
    let states = ["AR", "TX", "NY", "OK", "IL"];
    assert_eq!(
        causes(&states, &["AR new", "TX \u{1F642}", "NY new", "OK", "IL"]),
        "x3 Other"
    );
    assert_eq!(
        causes(&states, &["ARX", "TXX", "NY", "OK", "IL"]),
        "x2 Other"
    );
    assert_eq!(
        causes(&["10", "20", "ab"], &["10kg", "20kg", "ab"]),
        "x2 Other"
    );
    // Most of them are cut off, one of them inside a word.
    assert_eq!(
        causes(&["Win", "New", "San"], &["Winston", "New York", "San"]),
        "x2 CutOff<"
    );
}

#[test]
fn a_letter_without_its_dot_is_not_a_small_or_a_capital_one() {
    assert_eq!(cause("Sonoita", "Sono\u{131}ta"), "x1 Other");
    assert_eq!(cause("SONOITA", "Sonoita"), "x1 Case");
    let ignore_case = Allowed {
        case: true,
        ..Allowed::default()
    };
    let found = outcome(&["Sonoita"], &["Sono\u{131}ta"], ignore_case);
    assert_eq!(list(&found), "x1 Other");
}

#[test]
fn a_number_in_a_column_of_text_says_what_made_it_a_text() {
    let (first, second) = (["1 234,50", "5 kg", "7"], ["1234.5", "5 kg", "8"]);
    let found = outcome(&first, &second, Allowed::default());
    assert_eq!(list(&found), "x1 AsText, x1 Other");
    let because = Detail::Odd(Side::First, 1);
    assert_eq!(found.differences.causes[0].detail, because);
    // It makes no difference which value comes first.
    let found = outcome(&["5 kg", "1,5"], &["5 kg", "1.5"], Allowed::default());
    assert_eq!(list(&found), "x1 AsText");
    assert_eq!(cause("1.50 EUR", "1.50 USD"), "x1 Currency");
    // Sections of a book are not called numbers without a word about the others.
    assert_eq!(causes(&["1.10", "1.2.3"], &["1.1", "1.2.3"]), "x1 AsText");
}

#[test]
fn one_text_that_is_two_values_is_named() {
    let (first, second) = (["25/04/2026", "03/04/2026"], ["04/25/2026", "03/04/2026"]);
    assert_eq!(causes(&first, &second), "x1 SameText, ~1 Date");
}

#[test]
fn a_person_decides_what_counts() {
    let allowed = |case, words: &[&str], distance| Allowed {
        case,
        zeros: false,
        empty_words: words.iter().map(|word| (*word).to_owned()).collect(),
        distance: Distance::read(distance),
    };
    let by =
        |first: &str, second: &str, allowed: Allowed| list(&outcome(&[first], &[second], allowed));
    assert_eq!(
        by("Anna", "ANNA ", allowed(true, &[], "")),
        "~1 EdgeSpace>+Case"
    );
    assert_eq!(by("Anna", "HANNA", allowed(true, &[], "")), "x1 Other");
    let null = || allowed(false, &["NULL", "9999-12-31"], "");
    assert_eq!(by("null", "", null()), "~1 EmptyWord<");
    assert_eq!(by("9999-12-31", "NULL", null()), "~1 EmptyWord");
    assert_eq!(by("-", "", null()), "x1 EmptyWord<");
    // Such a word is an empty cell in every other way too.
    assert_eq!(by("NULL", "7", null()), "x1 Missing<");
    assert_eq!(by("9999-12-31", "2026-01-01", null()), "x1 Missing<");
    let zero = allowed(false, &["0"], "");
    let (first, second) = (["0", "0", "3.4.2026"], ["", "0", "2026-04-03"]);
    assert_eq!(causes(&first, &second), "x1 Missing>, x1 AsText");
    assert_eq!(
        list(&outcome(&first, &second, zero)),
        "~1 Date, ~1 EmptyWord<"
    );
    let cent = || allowed(false, &[], "0.01");
    assert_eq!(by("19.99", "20", cent()), "~1 Tolerance");
    assert_eq!(by("19.98", "20.00", cent()), "x1 Other");
    assert_eq!(by("-0.005", "0.005", cent()), "~1 Tolerance");
    assert_eq!(by("20,00", "19.99", cent()), "~1 Tolerance");
    assert_eq!(by("2026-01-01", "2026-01-02", cent()), "x1 Other");
}

#[test]
fn letter_by_letter_everything_is_a_change_and_still_has_its_reason() {
    let spec = CompareSpec {
        notation: Notation {
            exact: true,
            ..Notation::default()
        },
        ..CompareSpec::default()
    };
    let by = |first: &[&str], second: &[&str]| {
        let found = compare(first, second, spec.clone());
        list(&found.expect("nothing is asked"))
    };
    assert_eq!(
        by(&["1.50", "7 ", "a"], &["1.5", "7", "A"]),
        "x1 EdgeSpace<, x1 Number, x1 Case"
    );
    assert_eq!(by(&["1,234"], &["1234"]), "x1 Other");
}

#[test]
fn a_distance_is_read_and_shown_as_it_was_given() {
    for (text, shown) in [
        ("0.005", "0.005"),
        ("1", "1"),
        ("120", "120"),
        (".5", "0.5"),
        ("0", "0"),
        ("1.250", "1.25"),
    ] {
        let distance = Distance::read(text).map(|distance| distance.to_string());
        assert_eq!(distance.as_deref(), Some(shown), "{text}");
    }
    for text in [
        "", ".", "-1", "1,5", "5%", "1E+5", "1 000", "abc", "1.2.3", "\u{661}",
    ] {
        assert_eq!(Distance::read(text), None, "{text}");
    }
}
