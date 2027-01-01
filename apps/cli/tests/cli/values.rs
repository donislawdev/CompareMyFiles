//! Numbers and dates written in two ways, and what a person is told about them.

use crate::support::{folder, offered, refused, run_in, run_with};

/// Saved by a Polish Excel.
const POLISH: &[u8] = b"Id;Price;Sold;Seats\n\
    1;1 234,50 PLN;03.04.2026;7\n\
    2;5,00 PLN;25.04.2026;8\n\
    3;7,10 PLN;26.04.2026;9\n";
/// The same from another program. One price is another.
const ENGLISH: &[u8] = b"Id,Price,Sold,Seats\n\
    1,\"1,234.50\",2026-04-03,7\n\
    2,5,2026-04-25,8\n\
    3,7.20,2026-04-26,9\n";

#[test]
fn the_same_values_are_counted_apart_and_are_no_difference() {
    let without_the_last = |bytes: &[u8]| {
        let end = bytes
            .windows(2)
            .rposition(|two| two == b"\n3")
            .expect("three rows");
        bytes[..=end].to_vec()
    };
    let (polish, english) = (without_the_last(POLISH), without_the_last(ENGLISH));
    let folder = folder(
        "rewritten",
        &[
            ("pl.csv", POLISH),
            ("en.csv", ENGLISH),
            ("two pl.csv", &polish),
            ("two en.csv", &english),
        ],
    );
    let said = run_in(&folder, &["pl.csv", "en.csv", "--key", "Id"]);
    let expected = "\
pl.csv (3 rows)  en.csv (3 rows)
Rows matched by: 'Id'. Columns compared: 3.

1 changed   2 written differently   0 the same
0 only in the first file   0 only in the second file

What changed
  'Price' in 1 row: another value, such as '7,10 PLN' and '7.20'

Only written differently
  'Sold' in 3 rows: the same date or time written in another way, such as '03.04.2026' and '2026-04-03'
  'Price' in 2 rows: the same number written in another way, such as '1 234,50 PLN' and '1,234.50'

A row can have more than one cause, so these numbers can add up to more than the ones above.

Notes
  pl.csv: read as values separated by semicolon.
";
    assert_eq!(
        (said.code, said.out.as_str(), said.err.as_str()),
        (1, expected, "")
    );

    let two = ["two pl.csv", "two en.csv", "--key", "Id"];
    let said = run_in(&folder, &two);
    assert_eq!(said.code, 0, "{}", said.out);
    let end = "No differences in the values, only in the way they are written.";
    assert!(said.out.contains(end), "{}", said.out);
    // Whoever cares about the writing says so.
    let said = run_in(&folder, &[&two[..], &["--exact"]].concat());
    assert_eq!(said.code, 1, "{}", said.out);
    assert!(said.out.contains("2 changed   0 the same"), "{}", said.out);
}

#[test]
fn many_columns_written_differently_do_not_fill_the_screen() {
    let row = |of: &dyn Fn(usize) -> String| (0..12).map(of).collect::<Vec<_>>().join(";");
    let names = row(&|column| format!("C{column}"));
    let file = |price: &str| format!("Id;{names}\n1;{}\n", row(&|_| price.to_owned()));
    let (first, second) = (file("2,50"), file("2.5"));
    let folder = folder(
        "many",
        &[("a.csv", first.as_bytes()), ("b.csv", second.as_bytes())],
    );
    let said = run_in(&folder, &["a.csv", "b.csv", "--key", "Id"]);
    let lines = said.out.lines();
    let examples = lines.filter(|line| line.contains("such as '2,50' and '2.5'"));
    assert_eq!(examples.count(), 10, "{}", said.out);
    let rest = "\n  and 2 more causes\n";
    assert!(said.out.contains(rest), "{}", said.out);
}

/// Nothing is asked when the file itself shows the answer, but the person can still change it.
#[test]
fn an_answer_found_in_the_file_is_said() {
    let folder = folder(
        "answered",
        &[
            ("a.csv", b"Id,Sold,Price\n1,\"1,500\",0.99\n"),
            ("b.csv", b"Id,Sold,Price\n1,1500,0.99\n"),
        ],
    );
    let said = run_in(&folder, &["a.csv", "b.csv", "--key", "Id"]);
    let note = "  a.csv: '1,500' in 'Sold' can be read in two ways. It was read like the \
                other numbers of this file, which have the fraction after a point, as in 1,234.50. \
                If that is wrong, add --decimal first=comma\n";
    assert_eq!(said.code, 0, "{}", said.out);
    assert!(said.out.ends_with(note), "{}", said.out);
    let options = offered(note);
    assert_eq!(options, [["--decimal", "first=comma"]]);
    let said = run_with(&folder, ["a.csv", "b.csv"], &options);
    assert_eq!(said.code, 1, "{}", said.out);
}

/// Two questions at once. Every answer offered is run, and each of the four pairs of them gives
/// a result of its own.
#[test]
fn an_unclear_value_is_a_question_with_its_answers() {
    let folder = folder(
        "unclear",
        &[
            (
                "a.csv",
                b"Id,Due,Paid,Total\n1,03/04/2026,01/02/2026,\"1,234\"\n",
            ),
            (
                "b.csv",
                b"Id,Due,Paid,Total\n1,2026-04-03,2026-02-01,1234\n",
            ),
        ],
    );
    let files = ["a.csv", "b.csv"];
    let question = refused(&folder, 2, &files);
    for part in [
        "the numbers in 'Total' can be read in two ways",
        "the dates in 'Due', 'Paid' can be read in two ways",
        "'03/04/2026' in line 2 of 'a.csv' belongs to '2026-04-03' in line 2 of 'b.csv'",
        "If 'a.csv' writes the day first, add --dates first=day-first",
    ] {
        assert!(question.contains(part), "{part}\n{question}");
    }
    let answers = offered(&question);
    assert_eq!(answers.len(), 4, "{question}");
    for (numbers, dates, code) in [(0, 2, 0), (0, 3, 1), (1, 2, 1), (1, 3, 1)] {
        let options = [answers[numbers].clone(), answers[dates].clone()];
        let said = run_with(&folder, files, &options);
        assert_eq!(said.code, code, "{options:?}\n{}{}", said.out, said.err);
    }
}
