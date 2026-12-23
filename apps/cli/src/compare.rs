//! Loading two files, asking the engine and choosing the exit code.

use std::ffi::OsString;

use compare_engine::{CompareSpec, Comparison, InputSpec, Outcome, Plan, Progress, Unbalanced};

use crate::exit::Failure;
use crate::{exit, load, say};

pub struct Answer {
    pub text: String,
    pub code: u8,
}

/// # Errors
/// The reason why there is no result.
pub fn compare(
    files: &[OsString; 2],
    inputs: [InputSpec; 2],
    spec: &CompareSpec,
) -> Result<Answer, Failure> {
    let names = files
        .each_ref()
        .map(|file| say::visible(&file.to_string_lossy()));
    let loaded = load::both(files, &names, inputs)?;
    let identical = loaded.identical;
    let [first, second] = loaded.files;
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
