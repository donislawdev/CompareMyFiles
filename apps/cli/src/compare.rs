//! Loading two files, asking the engine and choosing the exit code.

use std::ffi::OsString;
use std::panic::resume_unwind;
use std::thread;

use compare_engine::{
    CompareSpec, Comparison, File, Outcome, Plan, Progress, ReadProblem, Reading, Step, Unbalanced,
};

use crate::{exit, say};

/// Why there is no result: what to tell and the exit code that goes with it.
pub struct Failure {
    pub code: u8,
    pub text: String,
}

pub struct Answer {
    pub text: String,
    pub code: u8,
}

/// # Errors
/// The reason why there is no result.
pub fn compare(files: &[OsString; 2], spec: &CompareSpec) -> Result<Answer, Failure> {
    let names = files
        .each_ref()
        .map(|file| say::visible(&file.to_string_lossy()));
    let [first, second] = files;
    let bytes = for_both([(first, &names[0]), (second, &names[1])], |(file, name)| {
        std::fs::read(file).map_err(|e| say::not_opened(name, file.as_ref(), &e))
    })?;
    let identical = bytes[0] == bytes[1];
    let [first, second] = bytes;
    let [first, second] = for_both(
        [(first, &names[0]), (second, &names[1])],
        |(bytes, name)| read(bytes).map_err(|problem| say::not_read(name, problem)),
    )?;
    let comparison = Comparison {
        first,
        second,
        identical,
    };
    let plan = comparison.plan(spec).map_err(|problems| Failure {
        code: exit::WRONG_ARGUMENTS,
        text: say::wrong_settings(&names, &comparison, &problems),
    })?;
    let outcome = finish(&comparison, plan).map_err(|Unbalanced(sums)| Failure {
        code: exit::OUR_MISTAKE,
        text: say::unbalanced(&sums),
    })?;
    let code = if outcome.differs() {
        exit::DIFFERENT
    } else {
        exit::SAME
    };
    let one_file = identical && lead_to_one_file(files);
    let text = say::result(&names, &comparison, &outcome, one_file);
    Ok(Answer { text, code })
}

/// Does the same with both files at once. When both fail, both reasons are told.
fn for_both<T: Send, R: Send>(
    items: [T; 2],
    work: impl Fn(T) -> Result<R, String> + Sync,
) -> Result<[R; 2], Failure> {
    let [first, second] = items;
    let (first, second) = thread::scope(|scope| {
        let second = scope.spawn(|| work(second));
        let first = work(first);
        (
            first,
            second.join().unwrap_or_else(|panic| resume_unwind(panic)),
        )
    });
    match (first, second) {
        (Ok(first), Ok(second)) => Ok([first, second]),
        (first, second) => {
            let problems = [first.err(), second.err()];
            let text = problems
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n");
            Err(Failure {
                code: exit::NOT_READ,
                text,
            })
        }
    }
}

fn read(bytes: Vec<u8>) -> Result<File, ReadProblem> {
    let mut reading = Reading::new(bytes)?;
    while reading.step()? == Step::More {}
    reading.finish()
}

fn finish(comparison: &Comparison, plan: Plan) -> Result<Outcome, Unbalanced> {
    let mut work = comparison.start(plan);
    loop {
        match comparison.step(work)? {
            Progress::More(next) => work = next,
            Progress::Done(outcome) => return Ok(outcome),
        }
    }
}

/// Also through a link or another way to write the path.
fn lead_to_one_file(files: &[OsString; 2]) -> bool {
    let [first, second] = files.each_ref().map(std::fs::canonicalize);
    matches!((first, second), (Ok(first), Ok(second)) if first == second)
}
