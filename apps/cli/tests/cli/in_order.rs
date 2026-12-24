//! Tables without a key, whose rows stand in the same order.

use crate::support::{folder, refused, run_in};

const MAY: &[u8] = b"Day,What,Sum,Balance\n1 May,card,20,980\n1 May,card,20,960\n2 May,fee,5,955\n\
    2 May,card,20,935\n3 May,fee,5,930\n3 May,card,20,910\n";
/// One payment was forgotten, so every balance below it is another one.
const MAY_AGAIN: &[u8] = b"Day,What,Sum,Balance\n1 May,card,20,980\n1 May,cash,43,937\n\
    1 May,card,20,917\n2 May,fee,5,912\n2 May,card,20,892\n3 May,fee,5,887\n3 May,card,20,867\n";

#[test]
fn a_row_more_does_not_spoil_the_rows_below() {
    let folder = folder("in order", &[("a.csv", MAY), ("b.csv", MAY_AGAIN)]);
    let asked = refused(&folder, 2, &["a.csv", "b.csv"]);
    assert!(
        asked.contains("--in-order matches them without such a column"),
        "{asked}"
    );
    let expected = "\
a.csv (6 rows)  b.csv (7 rows)
Rows matched by: the order they stand in. Columns compared: 4.

5 changed   1 the same
0 only in the first file   1 only in the second file

What changed
  'Balance' in 5 rows: another value, such as '960' and '917'
";
    let said = run_in(&folder, &["a.csv", "b.csv", "--in-order"]);
    assert_eq!((said.out.as_str(), said.err.as_str()), (expected, ""));
    assert_eq!(said.code, 1);
}

#[test]
fn rows_in_another_place_are_not_called_missing() {
    let folder = folder(
        "in another place",
        &[
            ("a.csv", b"a,b\n1,1\n2,2\n3,3\n4,4\n5,5\n"),
            ("one.csv", b"a,b\n5,5\n1,1\n2,2\n3,3\n4,4\n"),
            ("two.csv", b"a,b\n4,4\n5,5\n1,1\n2,2\n3,3\n"),
        ],
    );
    for (file, said) in [
        (
            "one.csv",
            "1 row is in both files, but in another place, so both of these numbers count it.",
        ),
        (
            "two.csv",
            "2 rows are in both files, but in another place, so both of these numbers count them.",
        ),
    ] {
        let answer = run_in(&folder, &["a.csv", file, "--in-order"]);
        assert!(answer.out.contains(said), "{}", answer.out);
    }
}

#[test]
fn a_row_matched_only_by_its_place_is_said() {
    let folder = folder(
        "not sure",
        &[
            ("a.csv", b"a,b\n1,1\n2,2\n3,3\n"),
            ("b.csv", b"a,b\n1,1\n8,9\n3,3\n"),
        ],
    );
    let said = run_in(&folder, &["a.csv", "b.csv", "--in-order"]);
    let note = "1 changed row has less than half of its values the same. It was matched only";
    assert!(said.out.contains(note), "{}", said.out);
}

#[test]
fn files_with_no_column_in_common_are_refused() {
    let folder = folder(
        "no common column",
        &[("a.csv", b"a,b\n1,2\n"), ("b.csv", b"c,d\n1,2\n")],
    );
    let said = refused(&folder, 2, &["a.csv", "b.csv", "--in-order"]);
    assert!(said.contains("no column is in both files"), "{said}");
    assert!(said.contains("Columns in 'b.csv': 'c', 'd'"), "{said}");
}
