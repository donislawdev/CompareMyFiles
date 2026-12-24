//! What the engine finds out itself: the key and the columns with another name.

use compare_engine::{
    Allowed, ColumnPair, CompareSpec, Comparison, KeyGuess, Notation, Outcome, PlanProblem,
    Renamed, Stop,
};
use proptest::prelude::*;

use crate::support::{finish, pair};

fn settings(key: &[&str], same_columns: &[[&str; 2]]) -> CompareSpec {
    // Every setting is named here, so a new one does not compile until it is tested.
    CompareSpec {
        key: key.iter().map(ToString::to_string).collect(),
        same_columns: same_columns
            .iter()
            .map(|names| names.map(str::to_owned))
            .collect(),
        notation: Notation::default(),
        allowed: Allowed::default(),
    }
}

fn columns(first: usize, second: usize) -> ColumnPair {
    ColumnPair { first, second }
}

/// The two files of a shop: the price has another name in the second one, one price is another
/// and one product is new.
fn shop() -> Comparison {
    let line = |row: usize, price: usize| format!("{row},tea {row},{price}.50\n");
    let first: String = (0..30).map(|row| line(row, row * 7 % 30)).collect();
    let second: String = (0..31)
        .map(|row| line(row, if row == 5 { 99 } else { row * 7 % 30 }))
        .collect();
    pair(
        &format!("Id,Name,Price\n{first}"),
        &format!("Id,Name,Cost\n{second}"),
    )
}

#[test]
fn a_change_under_another_name_is_found_in_two_steps() {
    let files = shop();
    let outcome = finish(&files, &settings(&[], &[])).expect("a result");
    assert_eq!(
        (&outcome.plan.key[..], outcome.plan.key_is_chosen),
        (&[columns(0, 0)][..], true)
    );
    assert_eq!(
        (outcome.ledger.changed, outcome.ledger.files[1].alone),
        (0, 1)
    );
    let (same, rows) = (29, 30);
    let pair = columns(2, 2);
    assert_eq!(outcome.renamed, [Renamed { pair, same, rows }]);
    assert!(outcome.differs());

    let outcome = finish(&files, &settings(&["Id"], &[["Price", "Cost"]])).expect("a result");
    assert_eq!((outcome.ledger.changed, outcome.ledger.same), (1, 29));
    assert_eq!(
        (outcome.renamed, outcome.plan.key_is_chosen),
        (vec![], false)
    );
}

#[test]
fn a_key_that_leads_nowhere_brings_a_better_one() {
    let files = shop();
    let by_name = |key: &str| {
        finish(
            &files,
            &settings(&[key], &[["Name", "Cost"], ["Price", "Name"]]),
        )
    };
    let outcome = by_name("Price").expect("a result");
    assert_eq!(outcome.ledger.files.map(|file| file.alone), [30, 31]);
    let (pair, partnered, looked_at) = (columns(0, 0), 30, 30);
    let better = KeyGuess {
        pair,
        partnered,
        looked_at,
    };
    assert_eq!(outcome.better_key, Some(better));
    let good = finish(&files, &settings(&["Id"], &[])).expect("a result");
    assert_eq!(good.better_key, None);
}

#[test]
fn a_key_with_another_name_is_proposed_and_not_used() {
    let files = pair("Id,A\n1,x\n2,x\n3,x\n", "Code,A\n3,x\n2,x\n1,x\n");
    let problem = PlanProblem::NoKey {
        best: None,
        renamed: Some(columns(0, 0)),
    };
    let answer = finish(&files, &settings(&[], &[])).err();
    assert_eq!(answer, Some(Stop::Settings(vec![problem])));
    let outcome = finish(&files, &settings(&[], &[["Id", "Code"]])).expect("a result");
    assert_eq!(
        (outcome.plan.key, outcome.ledger.same),
        (vec![columns(0, 0)], 3)
    );
}

#[test]
fn identical_files_need_no_key() {
    let text = "A,B\nx,1\nx,1\n";
    let mut files = pair(text, text);
    assert!(finish(&files, &settings(&[], &[])).is_err());
    files.identical = true;
    let outcome = finish(&files, &settings(&[], &[])).expect("a result");
    assert_eq!((outcome.ledger.same, outcome.plan.compared.len()), (2, 2));
    assert!(outcome.plan.key.is_empty() && !outcome.differs());
}

/// A table and what somebody made of it: rows that are gone, other values, other names.
fn some_files() -> impl Strategy<Value = [String; 2]> {
    let cell = || prop_oneof![Just(String::new()), "[a-c]", "[0-9]{1,2}"];
    let rows = proptest::collection::vec((0..40u8, cell(), cell(), 0..8u8), 0..15);
    let names = prop_oneof![Just("x,y,z"), Just("x,y,w"), Just("p,y,w"), Just("z,x,y")];
    (rows, names).prop_map(|(rows, names)| {
        let [mut first, mut second] = ["x,y,z", names].map(str::to_owned);
        for (x, y, z, fate) in rows {
            first += &format!("\n{x},{y},{z}");
            match fate {
                0 => {}
                1 => second += &format!("\n{x},{y},new"),
                2 => second += &format!("\nn{x},{y},{z}"),
                _ => second += &format!("\n{x},{y},{z}"),
            }
        }
        [first, second]
    })
}

proptest! {
    /// Whatever is in the files, there is a plan or a reason, and a chosen key means the same
    /// as the same key given by a person.
    #[test]
    fn a_chosen_key_is_like_a_given_one([first, second] in some_files()) {
        let files = pair(&first, &second);
        match finish(&files, &settings(&[], &[])) {
            Ok(outcome) => {
                let [key] = outcome.plan.key[..] else { panic!("{:?}", outcome.plan) };
                let names = files.first.table.names();
                let given = finish(&files, &settings(&[&names[key.first]], &[])).expect("a result");
                prop_assert_eq!(&outcome.ledger, &given.ledger);
                prop_assert_eq!(&outcome.renamed, &given.renamed);
                check_renamed(&outcome);
            }
            Err(Stop::Settings(problems)) => {
                prop_assert!(matches!(problems[..], [PlanProblem::NoKey { .. }]), "{:?}", problems);
            }
            Err(Stop::Unbalanced(sums)) => prop_assert!(false, "{:?}", sums),
        }
    }
}

/// Only columns without a partner may be proposed, each of them once.
fn check_renamed(outcome: &Outcome) {
    let [mut first, mut second] = outcome.plan.alone.clone();
    for Renamed { pair, same, rows } in &outcome.renamed {
        assert!(same <= rows && *rows > 0);
        let [of_first, of_second] =
            [(&mut first, pair.first), (&mut second, pair.second)].map(|(left, column)| {
                let before = left.len();
                left.retain(|&c| c != column);
                before - left.len()
            });
        assert_eq!((of_first, of_second), (1, 1));
    }
}
