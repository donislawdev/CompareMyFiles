//! Rows matched by the order they stand in, asked the way a window does it.

use compare_engine::{CompareSpec, InOrder, Ledger, MatchedBy, Outcome, PlanProblem, RowsBy, Side};
use proptest::prelude::*;

use crate::support::{finish, pair};

fn spec() -> CompareSpec {
    CompareSpec {
        rows: RowsBy::Order,
        ..CompareSpec::default()
    }
}

fn compare(first: &str, second: &str) -> Outcome {
    let outcome = finish(&pair(first, second), &spec()).expect("a result");
    assert_eq!(outcome.plan.by, MatchedBy::Order);
    outcome
}

fn found(outcome: &Outcome) -> InOrder {
    outcome.matches.in_order.expect("rows in their order")
}

#[test]
fn only_what_changed_is_a_difference() {
    let first = "Day,What,Sum\n1/2/2026,tea,5\n1/2/2026,tea,5\n13/2/2026,milk,7.50\n";
    let second = "Day,What,Sum\n2026-02-01,tea,5\n2026-02-01,bread,3\n2026-02-01,tea,5\n\
                  2026-02-13,milk,8.50\n";
    let outcome = compare(first, second);
    let Ledger {
        same,
        rewritten,
        changed,
        files,
    } = outcome.ledger;
    assert_eq!((same, rewritten, changed), (0, 2, 1));
    assert_eq!(files.map(|file| file.alone), [0, 1]);
    assert_eq!(outcome.matches.alone(Side::Second), [1]);
    assert_eq!(found(&outcome), InOrder::default());
}

/// Without a key two files of one column could be lists, and in a list the order means nothing.
#[test]
fn one_column_in_its_order_is_a_table() {
    let outcome = compare("a\n1\n2\n3\n", "a\n1\n3\n2\n");
    assert!(outcome.items.is_none());
    assert_eq!(outcome.ledger.same, 2);
    assert_eq!(outcome.ledger.files.map(|file| file.alone), [1, 1]);
    assert_eq!(found(&outcome).moved, 1);
}

#[test]
fn files_without_rows_or_without_a_common_column_are_answered() {
    let outcome = compare("a,b\n", "b,a\n1,2\n");
    assert_eq!(outcome.ledger.files.map(|file| file.alone), [0, 1]);
    assert!(!compare("a,b\n", "a,b\n").differs());
    let nothing = finish(&pair("a,b\n1,2\n", "c,d\n1,2\n"), &spec());
    assert_eq!(nothing.err(), Some(vec![PlanProblem::NothingInCommon]));
    // The other mistakes are said first, because they can be the reason.
    let mut wrong = spec();
    wrong.same_columns = vec![["a".into(), "x".into()]];
    let problems = finish(&pair("a,b\n1,2\n", "c,d\n1,2\n"), &wrong).expect_err("no x");
    assert!(matches!(problems[..], [PlanProblem::UnknownColumn { .. }]));
}

/// Files that are the same byte for byte need no search.
#[test]
fn identical_files_are_matched_row_by_row() {
    let mut files = pair("a,b\n1,1\n1,1\n", "a,b\n1,1\n1,1\n");
    files.identical = true;
    let outcome = finish(&files, &spec()).expect("a result");
    assert_eq!((outcome.ledger.same, outcome.matches.in_order), (2, None));
}

proptest! {
    /// The same rows with some of them removed: whatever repeats, no other row may be touched.
    /// Asked the other way round, the same rows are new.
    #[test]
    fn removed_rows_are_all_there_is(rows in proptest::collection::vec(("[ab]", "[12]", any::<bool>()), 0..60)) {
        let line = |(one, two, _): &(String, String, bool)| format!("{one},{two}\n");
        let all: String = rows.iter().map(line).collect();
        let kept: String = rows.iter().filter(|row| row.2).map(line).collect();
        let [all, kept] = [all, kept].map(|rows| format!("a,b\n{rows}"));
        let left = rows.iter().filter(|row| row.2).count() as u64;
        let removed = rows.len() as u64 - left;
        for (first, second, alone) in [(&all, &kept, [removed, 0]), (&kept, &all, [0, removed])] {
            let outcome = compare(first, second);
            prop_assert_eq!(outcome.ledger.files.map(|file| file.alone), alone);
            prop_assert_eq!(outcome.ledger.same, left);
        }
    }
}
