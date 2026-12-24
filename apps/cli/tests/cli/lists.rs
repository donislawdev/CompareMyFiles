//! Two lists, the way a person or a script compares them.

use std::path::Path;

use crate::support::{folder, offered, refused, run_in, run_typing, run_with};

/// Two lists copied from two places.
fn guests(test: &str) -> std::path::PathBuf {
    let first = "Ann\nBob\nbob \nEve\nKim\n007\n";
    let second = "EVE\nAnn\nDan\n7\nBob\n\n  \n";
    folder(
        test,
        &[("a.txt", first.as_bytes()), ("b.txt", second.as_bytes())],
    )
}

#[test]
fn two_lists_need_no_settings() {
    let folder = guests("lists");
    let expected = "\
a.txt (6 items, 5 different)  b.txt (5 items)
Compared as lists: every line is one item, also the first one, and the order does not matter.

2 only in the first list   2 only in the second list   3 in both lists

Only in the first list
  'Kim'
  '007'

Only in the second list
  'Dan'
  '7'

Repeated
  'Bob': 2 times in the first list, once in the second list, not always written the same way

Only written differently
  1 item: a difference in capital letters, such as 'Eve' and 'EVE'
  To count these as different items, add --exact

Almost the same items
  1 item: zeros at the start only in the first file, such as '007' and '7'
    To count them as one item, add --ignore-zeros

Notes
  b.txt: 1 empty row was skipped, in line 6.
  b.txt: 1 line with nothing but spaces was skipped.
";
    let said = run_in(&folder, &["a.txt", "b.txt"]);
    assert_eq!((said.out.as_str(), said.err.as_str()), (expected, ""));
    assert_eq!(said.code, 1);
}

#[test]
fn what_is_offered_for_lists_works() {
    let folder = guests("lists-offers");
    let files = ["a.txt", "b.txt"];
    let said = run_in(&folder, &files);
    let [exact, zeros] = &offered(&said.out)[..] else {
        panic!("{}", said.out);
    };
    let with_zeros = run_with(&folder, files, std::slice::from_ref(zeros));
    assert!(
        with_zeros.out.contains("4 in both lists") && !with_zeros.out.contains("Almost"),
        "{}",
        with_zeros.out
    );
    let with_exact = run_with(&folder, files, std::slice::from_ref(exact));
    assert!(
        with_exact.out.contains("4 only in the first list"),
        "{}",
        with_exact.out
    );
}

#[test]
fn a_question_about_lists_can_be_answered() {
    let folder = folder(
        "lists-question",
        &[("a.txt", b"03/04/2026\n"), ("b.txt", b"2026-04-03\n")],
    );
    let asked = refused(&folder, 2, &["a.txt", "b.txt"]);
    assert!(asked.contains("the dates in these lists"), "{asked}");
    let answers = offered(&asked);
    let codes = answers
        .iter()
        .map(|answer| run_with(&folder, ["a.txt", "b.txt"], std::slice::from_ref(answer)).code);
    // Only with the day first both are the third of April.
    assert_eq!(codes.collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn one_group_is_written_ready_to_be_used() {
    let folder = guests("lists-items");
    for (group, expected) in [
        ("first", "Kim\n007\n"),
        ("second", "Dan\n7\n"),
        ("both", "Ann\nBob\nEve\n"),
        ("repeated", "Bob\n"),
    ] {
        let said = run_in(&folder, &["a.txt", "b.txt", "--items", group]);
        assert_eq!((said.code, said.out.as_str()), (1, expected), "{group}");
        // What was unusual is still told, where it does not get into the items.
        assert!(said.err.contains("b.txt: 1 empty row"), "{}", said.err);
    }
    let tables = folder_of_tables();
    let said = refused(&tables, 2, &["a.csv", "b.csv", "--items", "first"]);
    assert!(said.contains("--list"), "{said}");
}

fn folder_of_tables() -> std::path::PathBuf {
    folder(
        "lists-tables",
        &[
            ("a.csv", b"Smith, Jan\nLis, Ewa\n"),
            ("b.csv", b"Lis, Ewa\nNowak, Ola\n"),
        ],
    )
}

#[test]
fn a_list_that_looks_like_a_table_is_a_list_when_somebody_says_so() {
    let folder = folder_of_tables();
    let asked = refused(&folder, 2, &["a.csv", "b.csv"]);
    let said = run_with(&folder, ["a.csv", "b.csv"], &offered(&asked)[..1]);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(said.out.contains("1 in both lists"), "{}", said.out);
    assert!(said.out.contains("  'Nowak, Ola'\n"), "{}", said.out);
}

/// What `--items` writes is a list again, also when an item has quotation marks or two lines.
#[test]
fn written_items_can_be_read_back() {
    let first = b"plain\n\"two\nlines\"\n\"\"\"quoted\"\"\"\n5\" pipe\n";
    let folder = folder("lists-back", &[("a.txt", first), ("none.txt", b"")]);
    let items = run_in(&folder, &["a.txt", "none.txt", "--list", "--items=first"]);
    let args = ["a.txt", "-", "--list", "--exact"];
    let back = run_typing(&folder, &args, items.out.as_bytes());
    assert_eq!(back.code, 0, "{}{}", items.out, back.out);
    assert!(back.out.contains("4 in both lists"), "{}", back.out);
}

#[test]
fn a_long_list_is_cut_and_says_how_to_get_the_rest() {
    let many: String = (0..5000).map(|item| format!("item {item}\n")).collect();
    let folder = folder(
        "lists-long",
        &[("a.txt", many.as_bytes()), ("b.txt", b"x\ny\n")],
    );
    let said = run_in(&folder, &["a.txt", "b.txt"]);
    assert!(said.out.lines().count() < 60, "{}", said.out);
    let rest = run_with(&folder, ["a.txt", "b.txt"], &offered(&said.out));
    assert_eq!(rest.out, many);
}

#[test]
fn standard_input_is_a_file_like_any_other() {
    let folder = guests("lists-typed");
    let said = run_typing(
        &folder,
        &["-", "a.txt"],
        b"Ann\r\nBob\r\nBob\r\nEve\r\nKim\r\n007",
    );
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    assert!(
        said.out.starts_with("standard input (6 items"),
        "{}",
        said.out
    );
    // A file that is not there is told without waiting for a list.
    let said = refused(&folder, 3, &["-", "missing.txt"]);
    assert!(
        said.contains("'missing.txt': there is no such file"),
        "{said}"
    );
    let nothing = run_typing(&folder, &["a.txt", "-"], b"");
    assert_eq!((nothing.code, nothing.out.as_str()), (3, ""));
    assert!(
        nothing.err.contains("'standard input': it is empty"),
        "{}",
        nothing.err
    );
}

#[test]
fn settings_that_do_not_go_together_are_all_named() {
    let said = refused(
        Path::new("."),
        2,
        &[
            "-",
            "-",
            "--list",
            "--key",
            "Id",
            "--tolerance=1",
            "--items=all",
        ],
    );
    for part in [
        "only one of the two files can be '-'",
        "'--key' cannot be used together with '--list'",
        "'--tolerance' cannot be used together with '--list'",
        "first, second, both or repeated",
    ] {
        assert!(said.contains(part), "{part} is missing in: {said}");
    }
    let folder = guests("lists-tolerance");
    let said = refused(&folder, 2, &["a.txt", "b.txt", "--tolerance", "1"]);
    assert!(said.contains("these files are lists"), "{said}");
}
