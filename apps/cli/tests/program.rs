//! The built program, run the way a person or a script runs it.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_compare-my-files"))
        .args(args)
        .output()
        .expect("it starts")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("the program writes UTF-8")
}

#[test]
fn no_arguments_show_the_help_and_succeed() {
    let (none, help) = (run(&[]), run(&["--help"]));
    assert_eq!(none.status.code(), Some(0));
    assert_eq!(none.stdout, help.stdout);
    assert!(text(&help.stdout).contains("Usage: compare-my-files"));
    assert!(help.stderr.is_empty());
}

#[test]
fn the_version_is_the_one_of_the_workspace() {
    let expected = format!("compare-my-files {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(text(&run(&["--version"]).stdout), expected);
}

#[test]
fn the_license_comes_from_the_program_itself() {
    assert!(text(&run(&["--license"]).stdout).contains("GNU GENERAL PUBLIC LICENSE"));
}

#[test]
fn a_wrong_argument_leaves_the_output_empty_and_names_every_mistake() {
    let answer = run(&["--keys", "--version", "a.csv"]);
    assert_eq!(answer.status.code(), Some(2));
    assert!(answer.stdout.is_empty());
    let said = text(&answer.stderr);
    assert!(
        said.contains("'--keys'") && said.contains("'a.csv'") && said.contains("--help"),
        "{said}"
    );
}
