//! The command line. It turns arguments into a request, asks the engine and writes the answer.

mod args;
mod closest;
mod compare;
mod exit;
mod fit;
mod interrupt;
mod load;
mod say;

use std::io::{ErrorKind, Write};
use std::panic::catch_unwind;
use std::process::ExitCode;

use args::Request;

fn main() -> ExitCode {
    interrupt::listen();
    // Rust has already written what went wrong and where.
    ExitCode::from(catch_unwind(run).unwrap_or_else(|_| {
        complain(say::OUR_MISTAKE);
        exit::OUR_MISTAKE
    }))
}

fn run() -> u8 {
    match args::read(std::env::args_os().skip(1).collect()) {
        Ok(Request::Help) => answer(say::HELP, exit::SAME),
        Ok(Request::Version) => {
            let text = format!("compare-my-files {}\n", compare_engine::VERSION);
            answer(&text, exit::SAME)
        }
        Ok(Request::License) => answer(include_str!("../../../LICENSE"), exit::SAME),
        Ok(Request::Compare(pair)) => match compare::compare(&pair) {
            Ok(done) => {
                if !done.notes.is_empty() {
                    complain(&done.notes);
                }
                answer(&done.text, done.code)
            }
            Err(failure) => {
                complain(&failure.text);
                failure.code
            }
        },
        Err(mistakes) => {
            mistakes
                .iter()
                .for_each(|mistake| complain(&say::mistake(mistake)));
            complain(say::SEE_HELP);
            exit::WRONG_ARGUMENTS
        }
    }
}

/// Writes to standard output. A reader that closed the pipe, such as `head`, has what it wanted.
fn answer(text: &str, code: u8) -> u8 {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => code,
        Err(e) if e.kind() == ErrorKind::BrokenPipe => code,
        Err(e) => {
            complain(&say::not_written(&e));
            exit::NOT_WRITTEN
        }
    }
}

#[expect(
    clippy::let_underscore_must_use,
    reason = "when even standard error is closed, the exit code still tells the truth"
)]
fn complain(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}
