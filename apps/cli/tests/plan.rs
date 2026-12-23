//! What the program finds out itself, and how it says so. Whatever it offers to copy is run here.

mod support;

use std::path::Path;

use support::{folder, refused, run_in};

const MAY: &[u8] = b"No,Product code,Price\n1,A1,5\n2,B2,6\n3,C3,7\n4,D4,8\n";
/// One product is new, so the numbers after it moved. The price has another name.
const JUNE: &[u8] = b"No,Product code,Cost\n1,A1,5\n2,N9,1\n3,B2,6\n4,C3,7\n5,D4,9\n";

/// The options after `add `, up to the end of the line, split the way a terminal does it.
fn offered(said: &str) -> Vec<Vec<String>> {
    let options = said.lines().filter_map(|line| line.split_once("add --"));
    options
        // Advice in general, with no name of a column.
        .filter(|(_, rest)| !rest.starts_with("key with its name"))
        .map(|(_, rest)| {
            let mut words = vec![String::new()];
            let mut quoted = false;
            for sign in format!("--{rest}").chars() {
                match sign {
                    '"' => quoted = !quoted,
                    ' ' if !quoted => words.push(String::new()),
                    other => words.last_mut().expect("a word").push(other),
                }
            }
            words
        })
        .collect()
}

fn run_with(folder: &Path, files: [&str; 2], more: &[Vec<String>]) -> support::Said {
    let more = more.iter().flatten().map(String::as_str);
    let args: Vec<&str> = files.into_iter().chain(more).collect();
    run_in(folder, &args)
}

#[test]
fn the_plan_is_said_and_can_be_confirmed() {
    let folder = folder("plan", &[("may.csv", MAY), ("june.csv", JUNE)]);
    let files = ["may.csv", "june.csv"];
    let expected = "\
may.csv (4 rows)  june.csv (5 rows)
Rows matched by: 'Product code'. Columns compared: 1.
The program chose this key. To use the same one every time, add --key \"Product code\"

3 changed   1 the same
0 only in the first file   1 only in the second file
Columns only in the first file: 'Price'
Columns only in the second file: 'Cost'
'Price' and 'Cost' may be one column, with the same value in 3 of 4 rows. To compare them, add \
--same-column Price Cost
";
    let said = run_with(&folder, files, &[]);
    assert_eq!(
        (said.code, said.out.as_str(), said.err.as_str()),
        (1, expected, "")
    );
    let options = offered(&said.out);
    assert_eq!(options.len(), 2);
    let confirmed = run_with(&folder, files, &options);
    assert_eq!(confirmed.code, 1, "{}", confirmed.err);
    assert!(
        confirmed.out.contains("Columns compared: 2.\n\n3 changed"),
        "{}",
        confirmed.out
    );
    assert!(offered(&confirmed.out).is_empty(), "{}", confirmed.out);
}

#[test]
fn without_a_sure_key_the_program_asks_and_does_not_guess() {
    let folder = folder(
        "ask",
        &[
            ("ids.csv", b"Id,State\n1,ok\n2,ok\n3,ok\n"),
            ("codes.csv", b"Code,State\n3,ok\n1,ok\n2,no\n"),
            ("others.csv", b"Id,State\n3,ok\n4,ok\n5,ok\n"),
            ("lines.csv", b"Order,Line\n1,1\n1,2\n2,1\n2,2\n"),
            ("more lines.csv", b"Order,Line\n1,1\n1,2\n2,1\n2,3\n"),
        ],
    );
    let renamed = refused(&folder, 2, &["ids.csv", "codes.csv"]);
    assert!(
        renamed.contains("'Id' in 'ids.csv' and 'Code' in 'codes.csv'"),
        "{renamed}"
    );
    let options = offered(&renamed);
    assert_eq!(options, [["--same-column", "Id", "Code"]]);
    let answer = run_with(&folder, ["ids.csv", "codes.csv"], &options);
    assert!(
        answer
            .out
            .contains("Rows matched by: 'Id' (in the second file 'Code')"),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("1 changed   2 the same"),
        "{}",
        answer.out
    );

    let few = refused(&folder, 2, &["ids.csv", "others.csv"]);
    assert!(few.contains("only 1 of 3 rows find a partner"), "{few}");
    let answer = run_with(&folder, ["ids.csv", "others.csv"], &offered(&few));
    assert!(
        answer.out.contains("0 changed   1 the same"),
        "{}",
        answer.out
    );

    let none = refused(&folder, 2, &["lines.csv", "more lines.csv"]);
    assert!(offered(&none).is_empty(), "{none}");
    assert!(none.contains("give --key for each of them"), "{none}");
}

#[test]
fn a_wrong_key_brings_another_one() {
    let folder = folder(
        "doubt",
        &[
            ("a.csv", b"Price,Id\n1,a\n2,b\n3,c\n"),
            ("b.csv", b"Price,Id\n7,a\n8,b\n9,c\n"),
        ],
    );
    let said = run_in(&folder, &["a.csv", "b.csv", "--key", "Price"]);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.out
            .contains("By 'Id' 3 of 3 rows find one. To use it, add --key Id"),
        "{}",
        said.out
    );
}

#[test]
fn a_result_of_nothing_but_the_key_says_so() {
    let folder = folder(
        "only key",
        &[
            ("a.csv", b"Id,A\n1,x\n2,y\n"),
            ("b.csv", b"Id,B\n1,p\n2,q\n"),
        ],
    );
    let said = run_in(&folder, &["a.csv", "b.csv"]);
    assert_eq!(said.code, 1);
    assert!(
        said.out.contains("No other column is in both files"),
        "{}",
        said.out
    );
}

/// A file from somebody else could name a column so that a copied line runs a program.
#[test]
fn a_dangerous_name_is_shown_and_not_offered() {
    let folder = folder(
        "danger",
        &[
            ("a.csv", b"Id,$(touch x)\n1,p\n2,q\n3,r\n"),
            ("b.csv", b"Id,`touch x`\n1,p\n2,q\n3,r\n"),
        ],
    );
    let said = run_in(&folder, &["a.csv", "b.csv"]);
    assert!(
        said.out
            .contains("'$(touch x)' and '`touch x`' may be one column"),
        "{}",
        said.out
    );
    assert!(
        said.out.contains("add --same-column with these two names"),
        "{}",
        said.out
    );
}

/// Whether the key has one name or two is a question about the names in the files, not about the
/// signs that stand for invisible characters on the screen.
#[test]
fn a_name_is_compared_as_it_is_in_the_file() {
    let marks = ["Id\u{200E}", "Id\u{200F}"];
    let [left, right] = marks.map(|name| format!("{name},V\n1,x\n2,y\n"));
    let folder = folder(
        "raw-names",
        &[
            ("line-end.csv", b"\"Id\n\",V\n1,x\n2,y\n"),
            ("plain.csv", b"Id,V\n1,x\n2,z\n"),
            ("left.csv", left.as_bytes()),
            ("right.csv", right.as_bytes()),
        ],
    );
    let one = run_in(&folder, &["line-end.csv", "plain.csv", "--key", "Id"]);
    assert!(
        one.out.contains("Rows matched by: 'Id\u{240A}'. "),
        "{}{}",
        one.out,
        one.err
    );
    let options = ["--same-column", marks[0], marks[1], "--key", marks[0]];
    let two = run_in(
        &folder,
        &[&["left.csv", "right.csv"][..], &options].concat(),
    );
    assert!(
        two.out
            .contains("'Id\u{FFFD}' (in the second file 'Id\u{FFFD}')"),
        "{}{}",
        two.out,
        two.err
    );
}

#[test]
fn settings_that_do_not_fit_are_all_named() {
    let folder = folder(
        "fit",
        &[("a.csv", b"Id,A\n1,x\n"), ("b.csv", b"Id,B,C\n1,x,y\n")],
    );
    let with = |more: &[&str]| {
        let args: Vec<&str> = ["a.csv", "b.csv"].iter().chain(more).copied().collect();
        refused(&folder, 2, &args)
    };
    let said = with(&[
        "--same-column",
        "A",
        "B",
        "--same-column",
        "A",
        "C",
        "--key",
        "Z",
    ]);
    for part in [
        "'A' of 'a.csv' was given after --same-column twice",
        "'a.csv' has no column 'Z'",
        "'b.csv' has no column 'Z'",
    ] {
        assert!(said.contains(part), "{part} is missing in: {said}");
    }
    let said = with(&["--same-column", "Id", "B", "--key", "Id"]);
    assert!(said.contains("'Id' is not clear as the key"), "{said}");
    // The second file has no such column, however the name is written.
    for name in ["A", " a"] {
        let said = with(&["--key", name]);
        assert!(
            said.contains("If it has another name there, give both names after --same-column"),
            "{said}"
        );
    }
}
