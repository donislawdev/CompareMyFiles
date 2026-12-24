//! Keys that are the same although they are written in two ways, and keys that repeat.

use compare_engine::{
    Allowed, CompareSpec, Notation, Outcome, PlanProblem, RowState, RowsBy, Unclear, ValueKind,
};
use proptest::prelude::*;

use crate::reasons::{list, short};
use crate::support::{finish, pair};
use crate::values::{DAY, MONTH, POINT};

/// Partners of the rows of the first file, matched by the column `k`.
fn partners(
    first: &str,
    second: &str,
    notation: Notation,
) -> Result<Vec<Option<usize>>, Vec<PlanProblem>> {
    let spec = CompareSpec {
        rows: RowsBy::Key(vec!["k".to_owned()]),
        notation,
        ..CompareSpec::default()
    };
    let files = pair(
        &format!("k;v\n{first}").replace(';', ","),
        &format!("k,v\n{second}"),
    );
    Ok(all_partners(&finish(&files, &spec)?))
}

fn all_partners(outcome: &Outcome) -> Vec<Option<usize>> {
    let rows = 0..outcome.tables[0].rows();
    rows.map(|row| outcome.matches.partner(row)).collect()
}

#[test]
fn a_key_can_be_written_differently_too() {
    let plain = Notation::default();
    let by = |first: &str, second: &str| partners(first, second, plain).expect("a result");
    assert_eq!(
        by("1 001;a\n1 002;b\n7;c", "7,c\n1001,a\n1002,b"),
        [Some(1), Some(2), Some(0)]
    );
    assert_eq!(
        by("25.04.2026;a\n26.04.2026;b", "2026-04-26,b\n2026-04-25,a"),
        [Some(1), Some(0)]
    );
    // Sections of a book: 1.1 and 1.10 are two of them, and 2.3 is not 2.30.
    assert_eq!(
        by("1.1;a\n1.10;b\n2.3;c", "1.1,a\n1.10,b\n2.30,c"),
        [Some(0), Some(1), None]
    );
    // A code among the keys makes all of them codes.
    assert_eq!(by("1.50;a\n007;b", "1.5,a\n007,b"), [None, Some(1)]);
    let exact = Notation {
        exact: true,
        ..plain
    };
    assert_eq!(partners("1.50;a", "1.5,a", exact), Ok(vec![None]));
}

#[test]
fn an_unclear_key_is_a_question() {
    let files = ("03/04/2026;a\n05/06/2026;b", "2026-04-03,a\n2026-06-05,b");
    let by = |dates| {
        partners(
            files.0,
            files.1,
            Notation {
                dates,
                ..Notation::default()
            },
        )
    };
    let Err(problems) = by([None; 2]) else {
        panic!("it has to ask");
    };
    let [
        PlanProblem::Unclear(Unclear {
            kind: ValueKind::Date,
            open,
            ..
        }),
    ] = problems[..]
    else {
        panic!("{problems:?}");
    };
    assert_eq!(open, [true, false]);
    assert_eq!(by([DAY, None]), Ok(vec![Some(0), Some(1)]));
    assert_eq!(by([MONTH, None]), Ok(vec![None, None]));
    // The same texts, and the person says that they are different days.
    let same = "03/04/2026;a\n04/03/2026;b";
    let dates = [DAY, MONTH];
    let found = partners(
        same,
        &same.replace(';', ","),
        Notation {
            dates,
            ..Notation::default()
        },
    );
    assert_eq!(found, Ok(vec![Some(1), Some(0)]));
}

/// Two tables with the columns `k` and `v`, matched by the first one.
fn compare(first: &str, second: &str, allowed: Allowed) -> Outcome {
    try_compare(first, second, allowed, Notation::default()).expect("a result")
}

/// Keys that were almost the same, written like the causes.
fn near(outcome: &Outcome) -> String {
    let near = outcome.near_keys.iter();
    let all = near.map(|near| short(RowState::Changed, near.rows, near.reasons));
    all.collect::<Vec<_>>().join(", ")
}

const fn ignoring([case, zeros]: [bool; 2]) -> Allowed {
    Allowed {
        case,
        zeros,
        empty_words: Vec::new(),
        distance: None,
    }
}

#[test]
fn a_space_in_a_key_does_not_part_two_rows() {
    let outcome = compare("A-1 ,x\nB-2,y\n", "B-2,y\nA-1,x\n", Allowed::default());
    assert_eq!(all_partners(&outcome), [Some(1), Some(0)]);
    assert_eq!(
        (list(&outcome).as_str(), near(&outcome).as_str()),
        ("~1 EdgeSpace<", "")
    );
    assert_eq!((outcome.ledger.rewritten, outcome.differs()), (1, false));
}

#[test]
fn letter_case_and_zeros_in_a_key_are_told_and_not_decided() {
    let (first, second) = (
        "ab,x\n007,x\nK\u{43E}d,x\nc d,x\n",
        "AB,x\n7,x\nKod,x\nC d ,x\n",
    );
    let by = |case, zeros| compare(first, second, ignoring([case, zeros]));
    let plain = by(false, false);
    assert_eq!(all_partners(&plain), [None; 4]);
    let mut all: Vec<_> = near(&plain).split(", ").map(str::to_owned).collect();
    all.sort_unstable();
    assert_eq!(
        all,
        [
            "x1 Case",
            "x1 EdgeSpace>+Case",
            "x1 LeadingZeros<",
            "x1 Lookalike<"
        ]
    );
    // What the person allows joins the rows, and the rest is still told.
    let case = by(true, false);
    assert_eq!(all_partners(&case), [Some(0), None, None, Some(3)]);
    assert_eq!(list(&case), "~1 Case, ~1 EdgeSpace>+Case");
    let both = by(true, true);
    assert_eq!(all_partners(&both), [Some(0), Some(1), None, Some(3)]);
    assert_eq!(
        (near(&both).as_str(), both.differs()),
        ("x1 Lookalike<", true)
    );
}

#[test]
fn the_same_text_goes_before_a_key_that_is_only_alike() {
    // The third row makes the program look at keys that are only alike.
    let first = "x,1\nx ,2\ny ,3\n";
    let second = "x ,2\nx,1\ny,3\n";
    let outcome = compare(first, second, Allowed::default());
    assert_eq!(all_partners(&outcome), [Some(1), Some(0), Some(2)]);
    assert_eq!(list(&outcome), "~1 EdgeSpace<");
}

#[test]
fn rows_with_a_repeated_key_meet_by_their_values() {
    // As texts no two rows are the same. As numbers and without spaces both are.
    let outcome = compare("a,1.50\na,x \n", "a,x\na,1.5\n", Allowed::default());
    assert_eq!(all_partners(&outcome), [Some(1), Some(0)]);
    assert_eq!((outcome.ledger.rewritten, outcome.ledger.changed), (2, 0));
    // Nothing is the same here, so the order of the file decides.
    let outcome = compare("a,1\na,2\n", "a,3\na,4\n", Allowed::default());
    assert_eq!(all_partners(&outcome), [Some(0), Some(1)]);
    assert_eq!(
        (outcome.ledger.changed, outcome.matches.repeated_keys),
        (2, [1, 1])
    );
}

#[test]
fn letter_by_letter_a_space_makes_another_key() {
    let exact = Notation {
        exact: true,
        ..Notation::default()
    };
    assert_eq!(partners("a ;x", "a,x", exact), Ok(vec![None]));
}

/// Keys that are the same, almost the same or something else.
fn some_rows() -> impl Strategy<Value = String> {
    // Some of these can be read in two ways.
    const KEYS: [&str; 18] = [
        "a",
        "a ",
        " A",
        "A",
        "b",
        "B  b",
        "b b",
        "007",
        "7",
        "7.0",
        "\u{430}",
        "",
        "\"1,234\"",
        "\"1,234 \"",
        "1234",
        "03/04/2026",
        " 03/04/2026",
        "2026-04-03",
    ];
    let row = (0..KEYS.len(), 0..3u8).prop_map(|(key, value)| format!("{},{value}\n", KEYS[key]));
    proptest::collection::vec(row, 0..9).prop_map(|rows| rows.concat())
}

/// The same as `compare`, for somebody who says how numbers and dates are written.
fn try_compare(
    first: &str,
    second: &str,
    allowed: Allowed,
    notation: Notation,
) -> Result<Outcome, Vec<PlanProblem>> {
    let spec = CompareSpec {
        rows: RowsBy::Key(vec!["k".to_owned()]),
        allowed,
        notation,
        ..CompareSpec::default()
    };
    let files = pair(&format!("k,v\n{first}"), &format!("k,v\n{second}"));
    finish(&files, &spec)
}

proptest! {
    /// Whatever made two rows meet, their keys are never a change, every row is counted, and it
    /// does not matter which file is the first one. Nobody is asked again what they have said.
    #[test]
    fn a_key_never_counts_as_a_change(
        first in some_rows(), second in some_rows(), ignored: [bool; 2], is_said: bool,
    ) {
        let notation = Notation {
            exact: false,
            decimal: if is_said { [POINT; 2] } else { [None; 2] },
            dates: if is_said { [DAY; 2] } else { [None; 2] },
        };
        let by = |first, second| try_compare(first, second, ignoring(ignored), notation);
        let (one, other) = match (by(&first, &second), by(&second, &first)) {
            (Ok(one), Ok(other)) => (one, other),
            (Err(one), Err(other)) => {
                prop_assert!(!is_said && one.len() == other.len(), "{:?}", one);
                return Ok(());
            }
            (one, other) => {
                prop_assert!(false, "asked only one way round: {:?} {:?}", one.err(), other.err());
                return Ok(());
            }
        };
        for cause in &one.differences.causes {
            prop_assert!(cause.pair.first > 0 || cause.state == RowState::Rewritten, "{}", list(&one));
        }
        let [there, back] = [&one, &other].map(|outcome| {
            let ledger = &outcome.ledger;
            [outcome.matches.pairs() as u64, ledger.same, ledger.files[0].alone, ledger.files[1].alone]
        });
        prop_assert_eq!(there, [back[0], back[1], back[3], back[2]]);
        // A row is told as almost matched only when it has no partner.
        let told: u64 = one.near_keys.iter().map(|near| near.rows).sum();
        prop_assert!(told <= one.ledger.files[1].alone);
    }
}
