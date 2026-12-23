//! The engine asked the way the window will ask it: bytes in, steps, and a result.

use std::collections::BTreeMap;

use compare_engine::{
    CompareSpec, Comparison, File, Ledger, Outcome, PlanProblem, Progress, Reading, Side, Step,
};
use proptest::prelude::*;

fn read(text: &str) -> File {
    let mut reading = Reading::new(text.as_bytes().to_vec()).expect("a text");
    while reading.step().expect("correct") == Step::More {}
    reading.finish().expect("a table")
}

fn compare(comparison: &Comparison, key: &[&str]) -> Outcome {
    // Every setting is named here, so a new one does not compile until it is tested.
    let spec = CompareSpec {
        key: key.iter().map(ToString::to_string).collect(),
    };
    let mut work = comparison.start(comparison.plan(&spec).expect("fits"));
    loop {
        match comparison.step(work).expect("the sums agree") {
            Progress::More(next) => work = next,
            Progress::Done(outcome) => return outcome,
        }
    }
}

fn pair(first: &str, second: &str) -> Comparison {
    Comparison {
        first: read(first),
        second: read(second),
        identical: false,
    }
}

#[test]
fn other_settings_do_not_need_the_files_again() {
    let files = pair("a,b\n1,2\n3,4\n", "a,b\n1,4\n3,2\n");
    let by = |key: &[&str]| {
        let Ledger {
            same,
            changed,
            files,
        } = compare(&files, key).ledger;
        (same, changed, files.map(|file| file.alone))
    };
    assert_eq!(by(&["a"]), (0, 2, [0, 0]));
    assert_eq!(by(&["b"]), (0, 2, [0, 0]));
    assert_eq!(by(&["a", "b"]), (0, 0, [2, 2]));
    let spec = CompareSpec { key: Vec::new() };
    assert_eq!(files.plan(&spec), Err(vec![PlanProblem::NoKey]));
}

#[test]
fn a_file_larger_than_one_step_is_read_whole() {
    let rows = 300_000;
    let line = |i: usize| format!("{i},some text that makes the row longer\n");
    let text: String = std::iter::once("Id,V\n".to_owned())
        .chain((0..rows).map(line))
        .collect();
    let mut reading = Reading::new(text.clone().into_bytes()).expect("a text");
    assert_eq!(reading.step(), Ok(Step::More));
    let backwards: String = std::iter::once("Id,V\n".to_owned())
        .chain((0..rows).rev().map(line))
        .collect();
    let outcome = compare(&pair(&text, &backwards), &["Id"]);
    assert_eq!(
        (outcome.ledger.same, outcome.ledger.changed),
        (rows as u64, 0)
    );
    assert_eq!(outcome.matches.partner(0), Some(rows - 1));
}

type Row = (String, String);
/// How many rows have a value, in the first and in the second file.
type Counts<'a> = BTreeMap<&'a str, [u64; 2]>;

/// The sums, counted in the plainest way: for each key, as many identical rows as both files
/// have, and as many pairs as the file with fewer such rows allows.
fn expected(first: &[Row], second: &[Row]) -> (u64, u64) {
    let mut keys: BTreeMap<&str, Counts> = BTreeMap::new();
    for (side, rows) in [first, second].into_iter().enumerate() {
        for (key, value) in rows.iter().filter(|(key, _)| !key.is_empty()) {
            keys.entry(key).or_default().entry(value).or_default()[side] += 1;
        }
    }
    let smaller = |[a, b]: [u64; 2]| a.min(b);
    let same: u64 = keys
        .values()
        .flat_map(BTreeMap::values)
        .copied()
        .map(smaller)
        .sum();
    let rows_of = |values: &Counts| {
        values
            .values()
            .fold([0, 0], |[a, b], [c, d]| [a + c, b + d])
    };
    (
        same,
        keys.values().map(rows_of).map(smaller).sum::<u64>() - same,
    )
}

fn some_rows() -> impl Strategy<Value = Vec<Row>> {
    proptest::collection::vec(("[abc]{0,1}", "[xyz]"), 0..12)
}

proptest! {
    #[test]
    fn the_sums_are_those_of_a_plain_count(first in some_rows(), second in some_rows()) {
        let text = |rows: &[Row]| {
            rows.iter().fold("k,v\n".to_owned(), |text, (k, v)| text + k + "," + v + "\n")
        };
        let files = pair(&text(&first), &text(&second));
        let Ledger { same, changed, files: counts } = compare(&files, &["k"]).ledger;
        prop_assert_eq!((same, changed), expected(&first, &second));
        prop_assert_eq!(counts.map(|c| c.rows), [first.len() as u64, second.len() as u64]);

        let Comparison { first, second, .. } = files;
        let swapped = Comparison { first: second, second: first, identical: false };
        let outcome = compare(&swapped, &["k"]);
        prop_assert_eq!((outcome.ledger.same, outcome.ledger.changed), (same, changed));
        prop_assert_eq!(outcome.matches.alone(Side::First).len() as u64, counts[1].alone);
    }
}
