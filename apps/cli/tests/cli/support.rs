//! Files for the built program and what it said about them.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A folder with these files, new for every test.
pub fn folder(test: &str, files: &[(&str, &[u8])]) -> PathBuf {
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

pub struct Said {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// The program with these arguments, not started yet.
pub fn program(folder: &Path, args: &[&str]) -> Command {
    let mut program = Command::new(env!("CARGO_BIN_EXE_compare-my-files"));
    program.args(args).current_dir(folder);
    program
}

pub fn run_in(folder: &Path, args: &[&str]) -> Said {
    said(program(folder, args).output().expect("it starts"))
}

/// Runs it with this text on standard input.
pub fn run_typing(folder: &Path, args: &[&str], typed: &[u8]) -> Said {
    let mut program = program(folder, args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("it starts");
    let mut input = program.stdin.take().expect("a pipe");
    input.write_all(typed).expect("written");
    drop(input);
    said(program.wait_with_output().expect("it ends"))
}

fn said(output: Output) -> Said {
    let Output {
        status,
        stdout,
        stderr,
    } = output;
    let text = |bytes| String::from_utf8(bytes).expect("the program writes UTF-8");
    Said {
        code: status.code().expect("it ends by itself"),
        out: text(stdout),
        err: text(stderr),
    }
}

/// Runs a comparison that has to end without a result and returns what was said.
pub fn refused(folder: &Path, code: i32, args: &[&str]) -> String {
    let said = run_in(folder, args);
    assert_eq!((said.code, said.out.as_str()), (code, ""), "{}", said.err);
    said.err
}

/// The options after `add `, up to the end of the line, split the way a terminal does it.
pub fn offered(said: &str) -> Vec<Vec<String>> {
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

pub fn run_with(folder: &Path, files: [&str; 2], more: &[Vec<String>]) -> Said {
    let more = more.iter().flatten().map(String::as_str);
    let args: Vec<&str> = files.into_iter().chain(more).collect();
    run_in(folder, &args)
}
