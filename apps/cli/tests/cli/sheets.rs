//! Workbooks: which sheet is compared, and what is said about it.

use std::fs;
use std::path::Path;

use crate::support::{folder, refused, run_in};
use crate::workbook::{Sheet, one_sheet, workbook};

const MAY: &str = r#"<sheetData><row><c t="str"><v>Id</v></c><c t="str"><v>Price</v></c></row><row><c><v>1</v></c><c><v>5</v></c></row><row><c><v>2</v></c><c><v>6.5</v></c></row></sheetData>"#;
const JUNE: &str = r#"<sheetData><row><c t="str"><v>Id</v></c><c t="str"><v>Price</v></c></row><row><c><v>1</v></c><c><v>5</v></c></row><row><c><v>2</v></c><c><v>7</v></c></row></sheetData>"#;

fn awkward(name: &str) -> Vec<u8> {
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/files");
    fs::read(files.join(name)).expect("the file is there")
}

#[test]
fn a_workbook_is_compared_with_a_csv_file() {
    let files: [(&str, &[u8]); 2] = [
        ("may.xlsx", &one_sheet(MAY)),
        ("june.csv", b"Id;Price\n1;5,00\n2;7,00\n"),
    ];
    let folder = folder("workbook and csv", &files);
    let said = run_in(&folder, &["may.xlsx", "june.csv", "--key", "Id"]);
    let expected = "\
may.xlsx (2 rows)  june.csv (2 rows)
Rows matched by: 'Id'. Columns compared: 1.

1 changed   1 written differently   0 the same
0 only in the first file   0 only in the second file

What changed
  'Price' in 1 row: another value, such as '6.5' and '7,00'

Only written differently
  'Price' in 1 row: the same number written in another way, such as '5' and '5,00'

Notes
  may.xlsx: read from the sheet 'Sheet1'.
  june.csv: read as values separated by semicolon.
";
    let answer = (said.code, said.out.as_str(), said.err.as_str());
    assert_eq!(answer, (1, expected, ""));
}

#[test]
fn a_question_about_sheets_comes_with_an_answer_that_works() {
    let names = ["May & co", "June"];
    let book = |names: [&str; 2]| {
        let [first, second] = names.map(|name| name.replace('&', "&amp;"));
        workbook(&[Sheet::new(&first, MAY), Sheet::new(&second, JUNE)], &[])
    };
    let (first, second) = (book(names), book(["July", "August"]));
    let folder = folder("two sheets", &[("a.xlsx", &first), ("b.xlsx", &second)]);
    let asked = refused(&folder, 2, &["a.xlsx", "b.xlsx", "--key", "Id"]);
    let expected = "\
error: cannot read 'a.xlsx': more than one of its sheets has values: 'May & co', 'June'. Say \
which one to compare, for example --sheet \"first=May & co\".
error: cannot read 'b.xlsx': more than one of its sheets has values: 'July', 'August'. Say \
which one to compare, for example --sheet \"second=July\".
";
    assert_eq!(asked, expected);
    let answers = ["--sheet", "first=May & co", "--sheet", "second=August"];
    let args = [&["a.xlsx", "b.xlsx", "--key", "Id"][..], &answers].concat();
    let said = run_in(&folder, &args);
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(said.out.contains("1 changed   1 the same"), "{}", said.out);

    let args = [
        "a.xlsx",
        "b.xlsx",
        "--sheet",
        "first=Jun",
        "--sheet",
        "second=x",
    ];
    let asked = refused(&folder, 2, &args);
    let expected =
        "it has no sheet 'Jun'. Did you mean 'June'? Its sheets are: 'May & co', 'June'.";
    assert!(asked.contains(expected), "{asked}");
    assert!(
        asked.contains("it has no sheet 'x'. Its sheets are:"),
        "{asked}"
    );
}

/// Two sheets of one file are two tables, though the bytes are the same.
#[test]
fn two_sheets_of_one_workbook_are_compared() {
    let book = workbook(&[Sheet::new("May", MAY), Sheet::new("June", JUNE)], &[]);
    let folder = folder("one workbook", &[("a.xlsx", &book)]);
    let sheets = ["--sheet", "first=May", "--sheet", "second=june"];
    let args = [&["a.xlsx", "a.xlsx", "--key", "Id"][..], &sheets].concat();
    let said = run_in(&folder, &args);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(
        said.out.contains("another value, such as '6.5' and '7'"),
        "{}",
        said.out
    );
    // The name of the file alone would not say which of the two sheets is meant.
    let start = "a.xlsx [May] (2 rows)  a.xlsx [June] (2 rows)\n";
    assert!(said.out.starts_with(start), "{}", said.out);
    let note = "a.xlsx [June]: read from the sheet 'June'.";
    assert!(said.out.contains(note), "{}", said.out);
    for not_said in ["the same file", "identical"] {
        assert!(!said.out.contains(not_said), "{}", said.out);
    }
}

#[test]
fn an_option_for_another_kind_of_file_is_refused() {
    let book = one_sheet(MAY);
    let files: [(&str, &[u8]); 3] = [
        ("a.xlsx", &book),
        ("b.xlsx", &book),
        ("c.csv", b"Id,Price\n1,5\n"),
    ];
    let folder = folder("useless options", &files);
    for (args, expected) in [
        (
            ["a.xlsx", "b.xlsx", "--separator", "comma"],
            &["'--separator' is for text files", "'b.xlsx' is a workbook"][..],
        ),
        (
            ["a.xlsx", "c.csv", "--encoding", "first=utf-8"],
            &["'--encoding' is for text files", "'a.xlsx' is a workbook"],
        ),
        (
            ["c.csv", "c.csv", "--sheet", "May"],
            &["'--sheet' is for workbooks", "'c.csv' has no sheets"],
        ),
        (
            ["a.xlsx", "c.csv", "--sheet", "second=May"],
            &["'c.csv' has no sheets"],
        ),
    ] {
        let said = refused(&folder, 2, &args);
        assert!(
            expected.iter().all(|part| said.contains(part)),
            "{args:?}: {said}"
        );
        // The same file given twice is one mistake.
        let lines: Vec<&str> = said.lines().collect();
        let is_repeated = lines.windows(2).any(|pair| pair[0] == pair[1]);
        assert!(!is_repeated, "{args:?}: {said}");
    }
    // One of the files can use it, so it is no mistake.
    for more in [
        ["--separator", "comma"],
        ["--sheet", "Sheet1"],
        ["--encoding", "utf-8"],
    ] {
        let args = [&["a.xlsx", "c.csv", "--key", "Id"][..], &more].concat();
        let said = run_in(&folder, &args);
        assert_eq!(said.code, 1, "{more:?}: {}", said.err);
    }
}

#[test]
fn what_is_unusual_in_a_sheet_is_said() {
    let names = [
        "hidden",
        "merged",
        "formulas",
        "duplicate-cell",
        "bad-text-index",
    ];
    let expected = [
        &[
            "2 hidden sheets with values were not compared: 'Sheet2', 'Sheet3'. Use --sheet \"first=Sheet2\" to compare one of them instead.",
            "1 hidden row was treated like the visible ones: 2.",
            "1 hidden column was treated like the visible ones: B.",
        ][..],
        &[
            "1 area of merged cells: A1:B1. Only the first cell of an area has its value, and the others are empty.",
        ],
        &[
            "1 formula was saved without a result, in cell B1. Its text was compared instead of it. To compare the results, open the file in Excel and save it.",
        ],
        &[
            "1 cell is in the file more than once: A1. Only the last value was compared, as in Excel.",
        ],
        &[
            "1 value could not be read and became '\u{FFFD}', in cell B1. The file is damaged there.",
        ],
    ];
    for (name, expected) in names.into_iter().zip(expected) {
        let folder = folder(name, &[("a.xlsx", &awkward(&format!("xlsx/{name}.xlsx")))]);
        let said = run_in(
            &folder,
            &["a.xlsx", "a.xlsx", "--header-row", "none", "--in-order"],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        for note in expected {
            assert!(said.out.contains(note), "{note}\nin: {}", said.out);
        }
    }
    // The advice about the hidden sheet works as it is.
    let folder = folder("hidden sheets", &[("a.xlsx", &awkward("xlsx/hidden.xlsx"))]);
    let more = ["--header-row", "none", "--in-order"];
    let args = [&["a.xlsx", "a.xlsx", "--sheet", "first=Sheet2"][..], &more].concat();
    let said = run_in(&folder, &args);
    assert!(
        said.out
            .contains("a.xlsx [Sheet2]: read from the sheet 'Sheet2'."),
        "{}",
        said.out
    );
}

#[test]
fn a_file_that_is_no_workbook_says_what_to_do() {
    let cases = [
        ("other/plain.ods", "an OpenDocument spreadsheet, like ODS"),
        (
            "hostile/deep-xml.xlsx",
            "it is damaged in 'xl/worksheets/sheet1.xml'",
        ),
    ];
    for (name, expected) in cases {
        let folder = folder("no workbook", &[("a.xlsx", &awkward(name))]);
        let said = refused(&folder, 3, &["a.xlsx", "a.xlsx"]);
        assert!(said.contains(expected), "{said}");
    }
}
