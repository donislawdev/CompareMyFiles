//! The built program, run the way a person or a script runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder with these files, new for every test.
fn folder(test: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the last run is removed");
    }
    fs::create_dir_all(&folder).expect("a folder");
    for (name, content) in files {
        fs::write(folder.join(name), content).expect("a file");
    }
    folder
}

struct Said {
    code: i32,
    out: String,
    err: String,
}

fn run_in(folder: &Path, args: &[&str]) -> Said {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_compare-my-files"))
        .args(args)
        .current_dir(folder)
        .output()
        .expect("it starts");
    let text = |bytes| String::from_utf8(bytes).expect("the program writes UTF-8");
    Said {
        code: status.code().expect("it ends by itself"),
        out: text(stdout),
        err: text(stderr),
    }
}

fn run(args: &[&str]) -> Said {
    run_in(Path::new("."), args)
}

/// Runs a comparison that has to end without a result and returns what was said.
fn refused(folder: &Path, code: i32, args: &[&str]) -> String {
    let said = run_in(folder, args);
    assert_eq!((said.code, said.out.as_str()), (code, ""), "{}", said.err);
    said.err
}

#[test]
fn no_arguments_show_the_help_and_succeed() {
    let (none, help) = (run(&[]), run(&["--help"]));
    assert_eq!(none.code, 0);
    assert_eq!(none.out, help.out);
    assert!(help.out.contains("Usage: compare-my-files"));
    assert!(help.err.is_empty());
}

#[test]
fn the_version_is_the_one_of_the_workspace() {
    let expected = format!("compare-my-files {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(run(&["--version"]).out, expected);
}

#[test]
fn the_license_comes_from_the_program_itself() {
    assert!(
        run(&["--license"])
            .out
            .contains("GNU GENERAL PUBLIC LICENSE")
    );
}

#[test]
fn wrong_arguments_are_all_named() {
    let said = refused(Path::new("."), 2, &["check", "--kye", "Id"]);
    for part in ["'./check'", "'--kye'", "'--key'", "--help"] {
        assert!(said.contains(part), "{part} is missing in: {said}");
    }
}

#[test]
fn a_comparison_accounts_for_every_row() {
    let folder = folder(
        "accounts",
        &[
            (
                "a.csv",
                b"Id,Name,Price,Old\n1,Tea,5,x\n2,Milk,3,x\n3,Salt,1,x\n\n,Loose,1,x\n",
            ),
            (
                "b.csv",
                b"price,ID,name\n3,2,Milk\n6,1,Tea\n9,7,Rice\n9,7,Oats\n",
            ),
        ],
    );
    let expected = "\
a.csv (4 rows)  b.csv (4 rows)
Rows matched by: 'Id'. Columns compared: 2.

1 changed   1 the same
2 only in the first file   2 only in the second file
Columns only in the first file: 'Old'

Notes
  a.csv: 1 empty row was skipped.
  a.csv: 1 row has no value in the key, so nothing in the other file belongs to it.
  b.csv: 1 key is in more than one row. Identical rows were paired first, the rest in the order \
of the file.
";
    for _ in 0..2 {
        let said = run_in(&folder, &["a.csv", "b.csv", "--key", "id"]);
        assert_eq!(
            (said.code, said.out.as_str(), said.err.as_str()),
            (1, expected, "")
        );
    }
}

#[test]
fn no_differences_end_with_zero() {
    let folder = folder(
        "same",
        &[
            ("a.csv", b"Id,V\n1,x\n2,y\n"),
            ("other order.csv", b"\xEF\xBB\xBFv,Id\r\ny,2\r\n\"x\",1\r\n"),
            ("no rows.csv", b"Id,V"),
            ("no rows either.csv", b"Id,V\n"),
            ("-strange.csv", b"Id,V\n1,x\n2,y\n\n"),
        ],
    );
    for files in [
        ["a.csv", "other order.csv"],
        ["no rows.csv", "no rows either.csv"],
        ["-strange.csv", "a.csv"],
    ] {
        let said = run_in(&folder, &["--key=Id", "--", files[0], files[1]]);
        assert_eq!(said.code, 0, "{files:?}: {}{}", said.out, said.err);
        assert!(said.out.contains("\nNo differences.\n"), "{}", said.out);
    }
}

#[test]
fn the_same_file_twice_has_no_differences_and_says_so() {
    // A row without a key has no pair in another file, but here every row has itself.
    let text = b"Id,V\n,x\n1,y\n1,z\n";
    let folder = folder("twice", &[("a.csv", text), ("copy.csv", text)]);
    let same = run_in(&folder, &["a.csv", "./a.csv", "--key", "Id"]);
    assert_eq!(same.code, 0, "{}", same.out);
    assert!(
        same.out.contains("Both names lead to the same file."),
        "{}",
        same.out
    );
    let copy = run_in(&folder, &["a.csv", "copy.csv", "--key", "Id"]);
    assert_eq!(copy.code, 0, "{}", copy.out);
    assert!(
        copy.out.contains("identical, byte for byte"),
        "{}",
        copy.out
    );
}

#[test]
fn a_key_that_does_not_fit_shows_the_columns() {
    let folder = folder(
        "keys",
        &[
            ("a.csv", b"Id,Name\n1,x\n"),
            ("b.csv", b"Code,\x1B[31mName\n1,x\n"),
        ],
    );
    let none = refused(&folder, 2, &["a.csv", "b.csv"]);
    assert!(
        none.contains("--key") && none.contains("'Id', 'Name'"),
        "{none}"
    );
    assert!(
        !none.contains('\x1B'),
        "a colour from the data reached the terminal"
    );
    let wrong = refused(
        &folder,
        2,
        &["a.csv", "b.csv", "--key", "Names", "--key", "Id"],
    );
    assert!(
        wrong.contains("'a.csv' has no column 'Names'. Did you mean 'Name'?"),
        "{wrong}"
    );
    assert!(wrong.contains("'b.csv' has no column 'Id'."), "{wrong}");
}

#[test]
fn files_that_cannot_be_read_are_both_named() {
    let folder = folder(
        "unreadable",
        &[
            ("empty.csv", b""),
            ("quote.csv", b"Id,V\n1,\"open\n"),
            ("old.csv", b"Id,V\n1,z\xB3oty\n"),
            ("book.xlsx", b"PK\x03\x04"),
        ],
    );
    for (first, second, parts) in [
        (
            "missing.csv",
            ".",
            [
                "'missing.csv': there is no such file",
                "'.': it is a folder",
            ],
        ),
        (
            "empty.csv",
            "quote.csv",
            ["'empty.csv': it is empty", "opened in line 2"],
        ),
        (
            "old.csv",
            "book.xlsx",
            ["line 2 is not text in UTF-8", "a packed file"],
        ),
    ] {
        let said = refused(&folder, 3, &[first, second, "--key", "Id"]);
        assert!(
            parts.iter().all(|part| said.contains(part)),
            "{parts:?} in: {said}"
        );
    }
}
