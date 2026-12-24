use alloc::string::String;
use alloc::vec::Vec;

use core::hash::BuildHasher;
use proptest::prelude::*;

use super::*;

fn all(first: &str, second: &str) -> Option<Reasons> {
    explain(first, second, ReasonSet::ALL)
}

/// The letters and digits of a text, which stay the same however it is written.
fn letters(text: &str) -> String {
    text.nfc().filter(|sign| sign.is_alphanumeric()).collect()
}

#[test]
fn a_text_is_not_explained_with_what_is_not_there() {
    for (first, second) in [
        ("Anna", "Hanna"),
        ("a b", "ab"),
        ("a-b", "a b"),
        ("7", "0"),
        ("0", ""),
        ("100", "1"),
        ("a\u{200D}b", "ab"),
        ("\u{17A}", "z"),
    ] {
        assert_eq!(all(first, second), None, "{first:?} {second:?}");
    }
    // Only what is asked for is looked at.
    assert!(all("Anna", "ANNA").is_some());
    assert_eq!(explain("Anna", "ANNA", ReasonSet::WRITING), None);
}

#[test]
fn zeros_are_cut_only_before_a_digit() {
    for (text, cut) in [
        ("007", "7"),
        ("0", "0"),
        ("00", "0"),
        ("0.5", "0.5"),
        ("00.5", "0.5"),
        ("0a", "0a"),
        ("  07", "  7"),
        ("a07", "a07"),
        ("0\u{200B}7", "0\u{200B}7"),
        ("", ""),
    ] {
        let signs = Signs::new(text, ReasonSet::of(Reason::LeadingZeros));
        assert_eq!(signs.collect::<String>(), cut, "{text:?}");
    }
}

#[test]
fn a_letter_before_the_first_accent_has_one_form() {
    for sign in '\0'..=char::MAX {
        let text = String::from(sign);
        if !may_be_composed(&text) {
            assert!(text.nfc().eq([sign]), "{sign:?}");
        }
    }
    assert!(may_be_composed("e\u{301}") && !may_be_composed("\u{E9}\u{2FF}"));
}

/// Each file has something else, and only what tells the two apart is a reason.
#[test]
fn a_reason_shows_only_where_it_is() {
    for (first, second, reason, shown) in [
        ("0\u{200B}7", "07", Reason::Invisible, [true, false]),
        (" 07", " 7", Reason::LeadingZeros, [true, false]),
        ("a\u{200B} ", "a\u{200B}", Reason::EdgeSpace, [true, false]),
        ("a", "\u{A0}a", Reason::EdgeSpace, [false, true]),
        ("a  b c", "a  b  c", Reason::DoubleSpace, [false, true]),
    ] {
        let expected = Some(Reasons::shown_in(reason, shown));
        assert_eq!(all(first, second), expected, "{first:?} {second:?}");
    }
}

/// Signs that are easy to mix up, several of each kind.
fn some_text() -> impl Strategy<Value = String> {
    let signs = "aAz0077 \t\n\r\u{A0}\u{2009}\u{200B}\u{FEFF}'\u{2019}-\u{2013}\u{430}\u{410}\u{E9}\u{C9}\u{301}\u{DF}s";
    let signs: Vec<char> = signs.chars().collect();
    proptest::collection::vec(proptest::sample::select(signs), 0..7)
        .prop_map(|signs| signs.into_iter().collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// The reasons are enough, none of them can be left out, and the order of the files does
    /// not matter.
    #[test]
    fn the_reasons_are_needed_and_enough(first in some_text(), second in some_text()) {
        prop_assume!(first != second);
        let Some(reasons) = all(&first, &second) else {
            return Ok(());
        };
        let set = reasons.all();
        prop_assert!(is_same(&first, &second, set));
        for reason in set.iter() {
            prop_assert!(!is_same(&first, &second, set.without(reason)), "{reason:?} of {set:?}");
        }
        let turned = all(&second, &first).expect("the same the other way round");
        prop_assert_eq!(turned.all(), set);
    }

    /// A text that is the same for some reasons is the same for more of them. Everything here
    /// relies on it: all reasons together give the first answer.
    #[test]
    fn more_reasons_never_tell_more_apart(
        first in some_text(), second in some_text(), some: u32, more: u32,
    ) {
        let all: Vec<Reason> = ReasonSet::ALL.iter().collect();
        let set = |bits: u32| {
            let mut set = ReasonSet::EMPTY;
            for (place, reason) in all.iter().enumerate() {
                set.add(*reason, bits >> place & 1 == 1);
            }
            set
        };
        if is_same(&first, &second, set(some)) {
            prop_assert!(is_same(&first, &second, set(some | more)), "{:?} {:?}", set(some), set(more));
        }
    }

    /// Simple texts take a shorter way, and it leads to the same answer. Texts that are the same
    /// have one hash, or they would never be compared.
    #[test]
    fn the_short_way_says_what_the_long_one_does(
        first in prop_oneof![some_text(), "[0a-cA-C1 ]{0,4}"],
        second in prop_oneof![some_text(), "[0a-cA-C1 ]{0,4}"],
        some: u32,
    ) {
        let mut set = ReasonSet::EMPTY;
        for (place, reason) in ReasonSet::ALL.iter().enumerate() {
            set.add(reason, some >> place & 1 == 1);
        }
        let is_one = is_same(&first, &second, set);
        prop_assert_eq!(is_one, are_same_signs(&first, &second, set), "{:?}", set);
        let hash_of = |text: &str, is_short: bool| {
            let mut hasher = foldhash::fast::FixedState::default().build_hasher();
            if is_short {
                hash(text, set, &mut hasher);
            } else {
                hash_signs(text, set, &mut hasher);
            }
            hasher.finish()
        };
        let [one, other] = [&first, &second].map(|text| hash_of(text, true));
        prop_assert_eq!(one, hash_of(&first, false));
        prop_assert!(!is_one || one == other, "{:?}", set);
    }

    /// What two texts begin with alike is left out, and that changes nothing.
    #[test]
    fn a_common_beginning_does_not_matter(
        begin in some_text(), first in some_text(), second in some_text(),
    ) {
        let [first, second] = [first, second].map(|end| alloc::format!("{begin}{end}"));
        prop_assume!(first != second);
        let is_explained = all(&first, &second).is_some();
        prop_assert_eq!(is_explained, is_same(&first, &second, ReasonSet::ALL));
    }

    /// Another way of writing never hides another letter or digit.
    #[test]
    fn only_the_writing_is_another_one(first in some_text(), second in some_text()) {
        if explain(&first, &second, ReasonSet::WRITING).is_some() {
            prop_assert_eq!(letters(&first), letters(&second));
        }
    }
}
