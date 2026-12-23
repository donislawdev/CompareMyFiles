//! The command line. It turns arguments into a request, asks the engine and writes the answer.

mod args;

use std::io::{ErrorKind, Write};
use std::process::ExitCode;

use args::Request;

const HELP: &str = "\
Compare two lists, tables or documents, and see why they differ.

This is an early development version. It cannot compare files yet.

Usage: compare-my-files [OPTION]

Options:
  -h, --help     Show this help
  -V, --version  Show the version
      --license  Show the license
";

/// The arguments have to be corrected.
const WRONG_ARGUMENTS: u8 = 2;
/// The result could not be written.
const NOT_WRITTEN: u8 = 4;

fn main() -> ExitCode {
    match args::read(std::env::args_os().skip(1).collect()) {
        Request::Help => answer(HELP),
        Request::Version => answer(&format!("compare-my-files {}\n", compare_engine::VERSION)),
        Request::License => answer(include_str!("../../../LICENSE")),
        Request::Unknown(list) => {
            for one in list {
                complain(&format!(
                    "error: unknown argument '{}'",
                    one.to_string_lossy()
                ));
            }
            complain("Run 'compare-my-files --help' to see what is allowed.");
            ExitCode::from(WRONG_ARGUMENTS)
        }
    }
}

/// Writes to standard output. A reader that closed the pipe, such as `head`, has what it wanted.
fn answer(text: &str) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            complain(&format!("error: the result could not be written: {e}"));
            ExitCode::from(NOT_WRITTEN)
        }
    }
}

/// Writes to standard error. When even that is closed, the exit code still tells the truth.
fn complain(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}
