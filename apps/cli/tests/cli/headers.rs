//! Files whose names of columns are not in the first line, or nowhere, and columns left out.

use crate::support::{folder, offered, refused, run_in, run_typing, run_with};

/// A title takes a different number of lines in each file.
const MAY: &[u8] = b"Sales report\nMay 2026\n\nId;Name;Price\n1;Tea;5,50\n2;Milk;6,00\n";
const JUNE: &[u8] = b"Sales report\n\nId;Name;Price\n1;Tea;5,50\n2;Milk;7,00\n";
const NO_NAMES: &[u8] = b"1,Tea,5.50\n2,Milk,6.00\n3,Salt,7.00\n";
const NAMES: &[u8] = b"Id,Product name,Price\n1,Tea,5.50\n2,Milk,6.00\n3,Salt,8.00\n";

#[test]
fn a_title_above_the_table_is_noticed_and_the_advice_works() {
    let folder = folder("title", &[("may.csv", MAY), ("june.csv", JUNE)]);
    let files = ["may.csv", "june.csv"];
    // Without the right separator these are lists of lines.
    let as_lists = run_with(&folder, files, &[]);
    assert!(
        as_lists.out.contains("Compared as lists"),
        "{}",
        as_lists.out
    );
    let options = offered(&as_lists.out);
    let expected = [["--header-row", "first=4"], ["--header-row", "second=3"]];
    assert_eq!(options, expected);
    let expected = "\
may.csv (2 rows)  june.csv (2 rows)
Rows matched by: 'Id'. Columns compared: 2.
The program chose this key. To use the same one every time, add --key Id

1 changed   1 the same
0 only in the first file   0 only in the second file

What changed
  'Price' in 1 row: another value, such as '6,00' and '7,00'

Notes
  may.csv: lines 1 to 3, above the names of the columns, were not compared.
  may.csv: read as values separated by semicolon.
  june.csv: lines 1 to 2, above the names of the columns, were not compared.
  june.csv: read as values separated by semicolon.
";
    let said = run_with(&folder, files, &options);
    assert_eq!(
        (said.code, said.out.as_str(), said.err.as_str()),
        (1, expected, "")
    );
}

/// Excel saves a title as wide as the table, and then the file is a table with strange names.
#[test]
fn a_title_is_the_first_advice_when_nothing_fits() {
    let files: [(&str, &[u8]); 2] = [
        ("may.csv", b"May;;\nId;Name;Price\n1;Tea;5\n2;Milk;5\n"),
        ("june.csv", b"June;;\nId;Name;Price\n8;Oil;5\n9;Salt;5\n"),
    ];
    let folder = folder("wide title", &files);
    for more in [&[][..], &["--key", "Id"], &["--in-order"]] {
        let args = [&["may.csv", "june.csv"], more].concat();
        let said = run_in(&folder, &args);
        let all = said.out + &said.err;
        let expected = [["--header-row", "first=2"], ["--header-row", "second=2"]];
        assert_eq!(offered(&all)[..2], expected, "{more:?}: {all}");
    }
}

#[test]
fn a_file_without_names_is_compared_from_its_first_row() {
    let folder = folder("no names", &[("a.csv", NO_NAMES), ("b.csv", NAMES)]);
    let asked = refused(&folder, 2, &["a.csv", "b.csv"]);
    assert_eq!(offered(&asked), [["--header-row", "first=none"]], "{asked}");
    assert!(
        asked.contains("'5.50' does not look like a name"),
        "{asked}"
    );
    let mut options = offered(&asked);
    let asked = refused(&folder, 2, &["a.csv", "b.csv", "--header-row=first=none"]);
    let by_place = "If the columns stand in the same order in both files, add --same-column A Id \
                    --same-column B \"Product name\" --same-column C Price";
    assert!(asked.contains(by_place), "{asked}");
    options.extend(offered(&asked));
    let said = run_with(&folder, ["a.csv", "b.csv"], &options);
    let result = "a.csv (3 rows)  b.csv (3 rows)\n\
                  Rows matched by: 'A' (in the second file 'Id'). Columns compared: 2.";
    assert!(said.out.starts_with(result), "{}{}", said.out, said.err);
    assert!(said.out.contains("1 changed   2 the same"), "{}", said.out);
    let note = "a.csv: read as a file without names of columns, so they are called by their \
                letters, as in Excel.";
    assert!(said.out.contains(note), "{}", said.out);
}

#[test]
fn files_without_names_that_are_wide_or_uneven_are_answered() {
    let files: [(&str, &[u8]); 3] = [
        ("a.csv", NO_NAMES),
        ("b.csv", b"Id,Price\n1,5\n2,6\n"),
        ("uneven.csv", b"1,Tea,5.50\n2,Milk\n3,Salt,7.00\n"),
    ];
    let folder = folder("no names, uneven", &files);
    let asked = refused(
        &folder,
        2,
        &["a.csv", "b.csv", "--header-row", "first=none"],
    );
    assert!(asked.contains("Say which column is which"), "{asked}");
    let said = run_in(&folder, &["a.csv", "uneven.csv", "--header-row", "none"]);
    let note = "1 row has fewer values than the first row, in line 2.";
    assert!(said.out.contains(note), "{}", said.out);
}

#[test]
fn a_line_without_names_is_a_question() {
    let folder = folder("wrong line", &[("may.csv", MAY), ("june.csv", JUNE)]);
    let args = ["may.csv", "june.csv", "--header-row", "3"];
    let said = refused(&folder, 2, &args);
    let expected = "error: cannot read 'may.csv': line 3 has no names of columns. The next row \
                    with values starts in line 4. If the names are there, give 4 after \
                    --header-row.\n";
    assert_eq!(said, expected);
    let args = ["may.csv", "june.csv", "--header-row", "7"];
    let said = refused(&folder, 2, &args);
    assert_eq!(
        said.matches("it has no values in line 7 or below").count(),
        2,
        "{said}"
    );
    // What is typed or comes from another program has lines too.
    let args = ["-", "june.csv", "--header-row", "3", "--key", "Id"];
    let said = run_typing(&folder, &args, b"Report\n\nId;Name;Price\n1;Tea;5,50\n");
    assert_eq!(said.code, 1, "{}", said.err);
    assert!(
        said.out.contains("standard input: lines 1 to 2, above"),
        "{}",
        said.out
    );
}

#[test]
fn the_same_bytes_with_two_headers_are_not_called_the_same() {
    let twice = b"Id,Price\n1,5\nId,Price\n1,5\n2,6\n";
    let folder = folder("two tables", &[("a.csv", twice), ("b.csv", twice)]);
    let args = ["a.csv", "b.csv", "--header-row", "second=3", "--key", "Id"];
    let said = run_in(&folder, &args);
    assert_eq!(said.code, 1, "{}{}", said.out, said.err);
    assert!(
        said.out.contains("a.csv (4 rows)  b.csv (2 rows)"),
        "{}",
        said.out
    );
}

#[test]
fn a_column_left_out_is_named_and_is_no_difference() {
    let files: [(&str, &[u8]); 2] = [
        ("a.csv", b"Id,Name,Changed,Old\n1,Tea,mon,x\n2,Milk,tue,y\n"),
        ("b.csv", b"Id,Name,CHANGED\n1,Tea,wed\n2,Milk,thu\n"),
    ];
    let folder = folder("left out", &files);
    let args = ["a.csv", "b.csv", "--key=Id"];
    let less = ["--ignore-column", "changed", "--ignore-column=Old"];
    let expected = "\
a.csv (2 rows)  b.csv (2 rows)
Rows matched by: 'Id'. Columns compared: 1.

0 changed   2 the same
0 only in the first file   0 only in the second file
Columns left out: 'Changed', 'Old'

No differences.
";
    let said = run_in(&folder, &[&args[..], &less].concat());
    assert_eq!(
        (said.code, said.out.as_str(), said.err.as_str()),
        (0, expected, "")
    );
    let only_key = [&args[..], &less, &["--ignore-column=name"]].concat();
    let said = run_in(&folder, &only_key);
    let how = "Rows matched by: 'Id'. No other column was compared.\n";
    assert!(said.out.contains(how), "{}", said.out);
    for (more, reason) in [
        (
            "--ignore-column=ID",
            "the column 'Id' was given after --ignore-column",
        ),
        (
            "--ignore-column=Nmae",
            "'a.csv' has no column 'Nmae'. Did you mean 'Name'?",
        ),
    ] {
        let said = refused(&folder, 2, &[&args[..], &[more]].concat());
        assert!(said.contains(reason), "{said}");
    }
    let all = ["Id", "Name", "Changed"].map(|name| format!("--ignore-column={name}"));
    let all = [&args[..2], &all.each_ref().map(String::as_str)].concat();
    let said = refused(&folder, 2, &all);
    let reason = "every column that is in both files is left out with --ignore-column";
    assert!(said.contains(reason), "{said}");
}
