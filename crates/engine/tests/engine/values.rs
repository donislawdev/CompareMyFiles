//! The same number or date written in two ways.

use std::fs;
use std::path::Path;

use compare_engine::{
    ColumnPair, CompareSpec, DateOrder, DecimalSign, InputSpec, Notation, Outcome, PlanProblem,
    RowState, Stop, Unclear, ValueKind,
};

use crate::support::{both, finish, pair};

pub const POINT: Option<DecimalSign> = Some(DecimalSign::Point);
pub const COMMA: Option<DecimalSign> = Some(DecimalSign::Comma);
pub const DAY: Option<DateOrder> = Some(DateOrder::DayFirst);
pub const MONTH: Option<DateOrder> = Some(DateOrder::MonthFirst);

/// Two files with the columns `k` and `v`. The key counts the rows.
pub fn compare(first: &[&str], second: &[&str], spec: CompareSpec) -> Result<Outcome, Stop> {
    let spec = CompareSpec {
        key: vec!["k".to_owned()],
        ..spec
    };
    let text = |values: &[&str]| {
        let rows = values.iter().enumerate();
        rows.fold("k,v\n".to_owned(), |text, (row, value)| {
            text + &format!("r{row},\"{}\"\n", value.replace('"', "\"\""))
        })
    };
    finish(&pair(&text(first), &text(second)), &spec)
}

fn by(notation: Notation) -> CompareSpec {
    CompareSpec {
        notation,
        ..CompareSpec::default()
    }
}

const fn sign(state: RowState) -> char {
    match state {
        RowState::Same => '=',
        RowState::Rewritten => '~',
        RowState::Changed => 'x',
    }
}

/// `=` the same, `~` written differently, `x` changed, or `?` when the program asks.
pub fn states(first: &[&str], second: &[&str], notation: Notation) -> String {
    let outcome = match compare(first, second, by(notation)) {
        Ok(outcome) => outcome,
        Err(stop) => {
            let one_question = matches!(&stop, Stop::Settings(all) if matches!(all[..], [PlanProblem::Unclear(_)]));
            assert!(one_question, "{stop:?}");
            return "?".to_owned();
        }
    };
    let states: String = (0..first.len())
        .map(|row| sign(outcome.differences.of(row)))
        .collect();
    let count = |wanted| states.chars().filter(|&state| state == wanted).count() as u64;
    let ledger = &outcome.ledger;
    assert_eq!(
        [ledger.same, ledger.rewritten, ledger.changed],
        ['=', '~', 'x'].map(count)
    );
    assert_eq!(outcome.differs(), ledger.changed > 0);
    // There is one column, so every row that differs has one cause.
    let causes = &outcome.differences.causes;
    for (state, rows) in [
        (RowState::Rewritten, ledger.rewritten),
        (RowState::Changed, ledger.changed),
    ] {
        let of_state = causes.iter().filter(|cause| cause.state == state);
        assert_eq!(of_state.map(|cause| cause.rows).sum::<u64>(), rows);
    }
    states
}

pub fn said(first: &[&str], second: &[&str]) -> String {
    states(first, second, Notation::default())
}

/// Pairs of files as programs save them, and what became of each row.
const FILES: [(&str, &str, &str); 3] = [
    ("prices-polish.csv", "prices-english.csv", "~~~"),
    ("dates.csv", "dates-after-excel.csv", "x=~"),
    ("accounts.csv", "accounts-after-excel.csv", "xx"),
];

#[test]
fn files_from_two_programs_are_compared_by_value() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/files/values");
    for (first, second, expected) in FILES {
        let bytes = [first, second].map(|name| fs::read(folder.join(name)).expect(name));
        let files = both([&bytes[0], &bytes[1]], InputSpec::default());
        let outcome = finish(&files, &CompareSpec::default()).expect(first);
        let rows = 0..files.first.table.rows();
        let found: String = rows.map(|row| sign(outcome.differences.of(row))).collect();
        assert_eq!(found, expected, "{first}");
    }
    let there = fs::read_dir(folder).expect("the folder").count();
    assert_eq!(there, FILES.len() * 2, "every file of the folder is tested");
}

#[test]
fn the_whole_column_shows_how_it_is_written() {
    // One value that fits only one notation is enough, in whichever row it stands.
    assert_eq!(said(&["1,234", "7,5"], &["1.234", "7.5"]), "~~");
    assert_eq!(said(&["1,234", "7.5"], &["1234", "7.5"]), "~=");
    assert_eq!(said(&["1,234", "7,5"], &["1234", "7,5"]), "x=");
    assert_eq!(
        said(&["03/04/2026", "25/04/2026"], &["2026-04-03", "2026-04-25"]),
        "~~"
    );
    assert_eq!(
        said(&["03/04/2026", "04/25/2026"], &["2026-04-03", "2026-04-25"]),
        "x~"
    );
    assert_eq!(
        said(&["1 234,50 z\u{142}", "5 z\u{142}"], &["1234.5", "6"]),
        "~x"
    );
}

#[test]
fn codes_are_compared_as_text() {
    for code in [
        "007",
        "1.2.3",
        "00-123",
        "A1",
        "1E5",
        "2026-02-30",
        "5 kg",
        "#5/0!",
    ] {
        assert_eq!(said(&["1.50", code], &["1.5", code]), "x=", "{code}");
        assert_eq!(said(&["1.50", "2"], &["1.5", code]), "xx", "{code}");
    }
    // A word says nothing about the numbers around it.
    for word in [
        "",
        "none",
        "N/A",
        "-",
        "#DIV/0!",
        "#DZIEL/0!",
        "#\u{A1}DIV/0!",
        "#N/D!",
    ] {
        assert_eq!(said(&["1.50", word], &["1.5", word]), "~=", "{word}");
        assert_eq!(said(&["1.50", word], &["1.5", "7"]), "~x", "{word}");
    }
    // Neither numbers with dates nor two kinds of money are one kind of value.
    assert_eq!(said(&["1.50", "2026-04-03"], &["1.5", "2026-04-03"]), "x=");
    assert_eq!(said(&["1.50 EUR", "2 USD"], &["1.5 EUR", "2 USD"]), "x=");
    assert_eq!(said(&["1.50 EUR"], &["1.50 USD"]), "x");
}

#[test]
fn a_question_is_asked_only_when_the_answer_matters() {
    // Nothing here depends on it.
    assert_eq!(said(&["1,234", "2,345"], &["1,234", "9,999"]), "=x");
    assert_eq!(said(&["03/04/2026"], &["05/04/2026"]), "x");
    assert_eq!(said(&["3/4/2026"], &["03/04/2026"]), "~");
    assert_eq!(
        said(&["03/04/2026", "05/06/2026"], &["04/03/2026", "05/06/2026"]),
        "x="
    );
    assert_eq!(said(&["03.04.2026"], &["2026-04-03"]), "~");
    // Here it does.
    assert_eq!(said(&["1,234"], &["1234"]), "?");
    assert_eq!(said(&["1,234"], &["1.234"]), "?");
    assert_eq!(said(&["03/04/2026"], &["2026-04-03"]), "?");
    assert_eq!(said(&["03/04/2026"], &["04/03/2026"]), "?");
}

#[test]
fn a_question_says_what_it_is_about_and_takes_the_answer() {
    let (first, second) = (["none", "1,234"], ["none", "1234"]);
    let problems = compare(&first, &second, CompareSpec::default()).err();
    let question = Unclear {
        pair: ColumnPair {
            first: 1,
            second: 1,
        },
        kind: ValueKind::Number,
        rows: [1, 1],
        open: [true, false],
    };
    assert_eq!(
        problems,
        Some(Stop::Settings(vec![PlanProblem::Unclear(question)]))
    );
    let by = |decimal| {
        states(
            &first,
            &second,
            Notation {
                decimal,
                ..Notation::default()
            },
        )
    };
    assert_eq!(by([POINT, None]), "=~");
    assert_eq!(by([COMMA, None]), "=x");
    assert_eq!(by([None, POINT]), "?");

    let swapped = (["03/04/2026"], ["04/03/2026"]);
    let by = |dates| {
        states(
            &swapped.0,
            &swapped.1,
            Notation {
                dates,
                ..Notation::default()
            },
        )
    };
    assert_eq!(by([DAY, MONTH]), "~");
    assert_eq!(by([DAY, DAY]), "x");
    // What the values show themselves is stronger than an answer.
    let dates = Notation {
        dates: [MONTH; 2],
        ..Notation::default()
    };
    let first = ["03/04/2026", "25/04/2026"];
    assert_eq!(states(&first, &["2026-04-03", "2026-04-25"], dates), "~~");
}

#[test]
fn one_text_can_be_two_values() {
    // The first file writes the day first and the second one the month.
    let (first, second) = (["25/04/2026", "03/04/2026"], ["04/25/2026", "03/04/2026"]);
    assert_eq!(said(&first, &second), "~x");
    assert_eq!(said(&["1,5", "1,234"], &["1.5", "1,234"]), "~x");
    let decimal = [COMMA, POINT];
    assert_eq!(
        states(
            &["1,234"],
            &["1,234"],
            Notation {
                decimal,
                ..Notation::default()
            }
        ),
        "x"
    );
}

#[test]
fn exactly_means_letter_by_letter() {
    let exact = Notation {
        exact: true,
        ..Notation::default()
    };
    assert_eq!(
        states(&["1.50", "1,234", "a"], &["1.5", "1234", "a"], exact),
        "xx="
    );
}

#[test]
fn the_rest_of_the_file_and_the_other_file_can_answer_together() {
    let notation = |first: &str, second: &str| {
        let files = pair(first, second);
        let spec = CompareSpec {
            key: vec!["k".to_owned()],
            ..CompareSpec::default()
        };
        let outcome = finish(&files, &spec).ok()?;
        let notation = outcome.plan.notation;
        Some((outcome.ledger.changed, notation, outcome.answered.len()))
    };
    let clean = "k,v,w\nr0,1500,x\nr1,7,x\n";
    let point = Notation {
        decimal: [POINT, None],
        ..Notation::default()
    };
    let comma = Notation {
        decimal: [COMMA, None],
        ..point
    };
    // Any column will do, also one that only this file has.
    let first = "k,v,w,only here\nr0,\"1,500\",x,0.5\nr1,7,x,12\n";
    assert_eq!(notation(first, clean), Some((0, point, 1)));
    let first = "k,v,w\nr0,\"1,500\",\"0,5\"\nr1,7,none\n";
    assert_eq!(
        notation(first, "k,v,w\nr0,1.5,0.5\nr1,7,\n"),
        Some((1, comma, 1))
    );
    // One sign is not enough: the other file does not agree with the other column.
    assert_eq!(notation(first, clean), None);
    // Two columns that do not agree, codes, and the other file say nothing.
    let first = "k,v,w,z\nr0,\"1,500\",\"0,5\",0.5\nr1,7,none,2\n";
    assert_eq!(notation(first, clean), None);
    let first = "k,v,w\nr0,\"1,500\",0.5\nr1,7,007\n";
    assert_eq!(notation(first, clean), None);
    let first = "k,v,w\nr0,\"1,500\",x\nr1,7,x\n";
    assert_eq!(notation(first, "k,v,w\nr0,1500,0.5\nr1,7,x\n"), None);
    // The key can be unclear too. Here the day comes first, as 25/04/2026 shows.
    let first = "k,v\n03/04/2026,25/04/2026\n05/06/2026,\n";
    let second = "k,v\n2026-06-05,\n2026-04-03,2026-04-25\n";
    let dates = Notation {
        dates: [DAY, None],
        ..Notation::default()
    };
    assert_eq!(notation(first, second), Some((0, dates, 1)));
}

/// Partners of the rows of the first file, matched by the column `k`.
fn partners(first: &str, second: &str, notation: Notation) -> Result<Vec<Option<usize>>, Stop> {
    let spec = CompareSpec {
        key: vec!["k".to_owned()],
        notation,
        ..CompareSpec::default()
    };
    let files = pair(
        &format!("k;v\n{first}").replace(';', ","),
        &format!("k,v\n{second}"),
    );
    let outcome = finish(&files, &spec)?;
    Ok((0..files.first.table.rows())
        .map(|row| outcome.matches.partner(row))
        .collect())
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
    let Err(Stop::Settings(problems)) = by([None; 2]) else {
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
