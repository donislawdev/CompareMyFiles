//! Two lists: which items are only on one of them, and which repeat.

use std::collections::BTreeMap;

use compare_engine::{
    Allowed, CompareSpec, Distance, Header, InputSpec, Items, Notation, Outcome, PlanProblem,
    RowsBy, Side,
};
use proptest::prelude::*;

use crate::reasons::list;
use crate::support::{both, finish};

const AS_LIST: InputSpec = InputSpec {
    encoding: None,
    separator: None,
    sheet: None,
    header: Header::First,
    is_list: true,
};

fn compare(first: &str, second: &str, input: &InputSpec, spec: &CompareSpec) -> Outcome {
    let files = both([first.as_bytes(), second.as_bytes()], input);
    finish(&files, spec).expect("a result")
}

/// The items of `only first|only second|both|repeated`, and a repeated one with its times.
fn groups(outcome: &Outcome) -> String {
    let Items {
        only,
        both,
        repeated,
    } = outcome.items.as_ref().expect("lists");
    let text = |side: Side, row: u32| {
        let table = &outcome.tables[side.index()];
        table.text(outcome.plan.key[0].of(side), row as usize)
    };
    let one = |side: Side| {
        let rows = only[side.index()].iter();
        rows.map(|&row| text(side, row)).collect::<Vec<_>>()
    };
    let both: Vec<_> = both.iter().map(|rows| text(Side::First, rows[0])).collect();
    let repeated: Vec<String> = repeated
        .iter()
        .map(|item| {
            let name = match item.rows {
                [Some(row), _] => text(Side::First, row),
                [None, row] => text(Side::Second, row.expect("it is somewhere")),
            };
            let sign = if item.is_rewritten { "~" } else { "" };
            format!("{sign}{name}x{}:{}", item.times[0], item.times[1])
        })
        .collect();
    let all = [one(Side::First), one(Side::Second), both];
    let all = all.map(|items| items.join(" "));
    format!("{}|{}", all.join("|"), repeated.join(" "))
}

#[test]
fn every_item_is_in_one_group_and_the_order_does_not_matter() {
    let by = |first, second| {
        let outcome = compare(
            first,
            second,
            &InputSpec::default(),
            &CompareSpec::default(),
        );
        (groups(&outcome), outcome.differs())
    };
    // The first line is an item too, and nobody had to say that these are lists.
    let (found, differs) = by("pear\nplum\nfig\nplum\n", "fig\nkiwi\npear\nfig\n");
    assert_eq!(
        (found.as_str(), differs),
        ("plum|kiwi|pear fig|plumx2:0 figx1:2", true)
    );
    let (found, differs) = by("a\nb\nb\n", "b\na\nb\n");
    assert_eq!((found.as_str(), differs), ("||a b|bx2:2", false));
    // The same items, but one of them not as many times.
    let (found, differs) = by("a\nb\nb\n", "b\na\n");
    assert_eq!((found.as_str(), differs), ("||a b|bx2:1", true));
}

#[test]
fn an_item_written_differently_is_still_one() {
    let (first, second) = ("Anna\nanna \nNo 1\n007\n", "ANNA\nNo  1\n7\n");
    let by = |spec: &CompareSpec| compare(first, second, &AS_LIST, spec);
    let outcome = by(&CompareSpec::default());
    assert_eq!(groups(&outcome), "007|7|Anna No 1|~Annax2:1");
    let near = &outcome.near_keys;
    assert_eq!((near.len(), near[0].rows), (1, 1));
    let zeros = CompareSpec {
        allowed: Allowed {
            zeros: true,
            ..Allowed::default()
        },
        ..CompareSpec::default()
    };
    let outcome = by(&zeros);
    assert_eq!(groups(&outcome), "||Anna No 1 007|~Annax2:1");
    assert!(outcome.near_keys.is_empty());
    let exact = CompareSpec {
        notation: Notation {
            exact: true,
            ..Notation::default()
        },
        ..CompareSpec::default()
    };
    assert_eq!(groups(&by(&exact)), "Anna anna  No 1 007|ANNA No  1 7||");
}

#[test]
fn numbers_and_dates_are_items_by_their_value() {
    let by = |first, second| groups(&compare(first, second, &AS_LIST, &CompareSpec::default()));
    assert_eq!(by("1.50\n1 000\n3\n", "1000\n1.5\n"), "3||1.50 1 000|");
    assert_eq!(by("25.04.2026\n", "2026-04-25\n"), "||25.04.2026|");
    // A code among the items makes all of them codes, like in a column of a table.
    assert_eq!(by("1.50\n007\n", "1.5\n007\n"), "1.50|1.5|007|");
}

#[test]
fn lines_without_an_item_are_counted_and_are_no_difference() {
    let outcome = compare("a\n  \n\t\n", "a\n", &AS_LIST, &CompareSpec::default());
    assert_eq!(
        (groups(&outcome).as_str(), outcome.differs()),
        ("||a|", false)
    );
    assert_eq!(outcome.matches.without_key, [2, 0]);
    // A list with nothing on it is a list.
    let outcome = compare("", "a\n", &AS_LIST, &CompareSpec::default());
    assert_eq!(
        (groups(&outcome).as_str(), outcome.differs()),
        ("|a||", true)
    );
    let outcome = compare("", "", &AS_LIST, &CompareSpec::default());
    assert_eq!(
        (groups(&outcome).as_str(), outcome.differs()),
        ("|||", false)
    );
}

#[test]
fn any_sign_can_be_in_an_item() {
    let first = "sep=;\nSmith, Jan;1\n\"two\nlines\"\n\"say \"\"hi\"\"\"\n";
    let outcome = compare(first, "Smith, Jan;1\n", &AS_LIST, &CompareSpec::default());
    assert_eq!(
        groups(&outcome),
        "sep=; two\nlines say \"hi\"||Smith, Jan;1|"
    );
}

#[test]
fn a_named_column_makes_a_table_of_one_column() {
    let files = both([b"Id\n1\n2\n", b"Id\n2\n3\n"], &InputSpec::default());
    let key = CompareSpec {
        rows: RowsBy::Key(vec!["Id".to_owned()]),
        ..CompareSpec::default()
    };
    let table = finish(&files, &key).expect("a result");
    assert!(table.items.is_none() && !table.plan.is_list());
    assert_eq!(table.ledger.files.map(|file| file.rows), [2, 2]);
    let distance = Distance::read("1");
    let tolerance = CompareSpec {
        allowed: Allowed {
            distance,
            ..Allowed::default()
        },
        ..CompareSpec::default()
    };
    let refused = finish(&files, &tolerance).err();
    assert_eq!(refused, Some(vec![PlanProblem::OnlyForTables]));
}

#[test]
fn one_item_in_every_line_does_not_take_the_square_of_the_lines() {
    let text = "the same\n".repeat(100_000);
    let outcome = compare(
        &text,
        &(text.clone() + "THE SAME\n"),
        &AS_LIST,
        &CompareSpec::default(),
    );
    assert_eq!(groups(&outcome), "||the same|~the samex100000:100001");
}

const ITEMS: [&str; 11] = [
    "a", " a", "A", "b", "b\u{A0}", "c c", "C  c", "007", "7", " ", "\t",
];

/// What makes two of these items one: no spaces around, one space inside and small letters.
fn plain(item: &str) -> String {
    let words: Vec<&str> = item.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

proptest! {
    /// The groups are what anybody gets who counts the items one by one.
    #[test]
    fn the_groups_agree_with_plain_counting(lists in any::<[Vec<prop::sample::Index>; 2]>()) {
        let lists = lists.map(|list| list.iter().map(|at| *at.get(&ITEMS)).collect::<Vec<_>>());
        let mut times: BTreeMap<String, [u64; 2]> = BTreeMap::new();
        for (side, list) in lists.iter().enumerate() {
            for item in list.iter().filter(|item| !item.trim().is_empty()) {
                times.entry(plain(item)).or_default()[side] += 1;
            }
        }
        let texts = lists.map(|list| list.iter().map(|item| format!("{item}\n")).collect::<String>());
        let outcome = compare(&texts[0], &texts[1], &AS_LIST, &CompareSpec::default());
        let items = outcome.items.as_ref().expect("lists");
        let count = |is_wanted: fn(&[u64; 2]) -> bool| times.values().filter(|t| is_wanted(t)).count();
        prop_assert_eq!(items.only[0].len(), count(|t| t[1] == 0));
        prop_assert_eq!(items.only[1].len(), count(|t| t[0] == 0));
        prop_assert_eq!(items.both.len(), count(|t| t[0] > 0 && t[1] > 0));
        let mut repeated: Vec<[u64; 2]> = items.repeated.iter().map(|item| item.times).collect();
        let mut expected: Vec<[u64; 2]> = times.values().copied().filter(|t| t[0].max(t[1]) > 1).collect();
        repeated.sort_unstable();
        expected.sort_unstable();
        prop_assert_eq!(repeated, expected);
        prop_assert_eq!(outcome.differs(), times.values().any(|t| t[0] != t[1]));
        prop_assert_eq!(outcome.ledger.changed, 0, "{}", list(&outcome));
    }
}
