//! Loading two files, asking the engine and choosing the exit code.

use std::ffi::OsString;
use std::io::{IsTerminal, stdout};

use compare_engine::{CompareSpec, Comparison, Outcome, Progress, Stop, Unbalanced};

use crate::args::{Pair, STANDARD_INPUT};
use crate::exit::Failure;
use crate::{exit, fit, load, say};

pub struct Answer {
    pub text: String,
    /// For standard error, when the text is only for another program.
    pub notes: String,
    pub code: u8,
}

/// # Errors
/// The reason why there is no result.
pub fn compare(pair: &Pair) -> Result<Answer, Failure> {
    let files = &pair.files;
    let names = files.each_ref().map(|file| {
        if file == STANDARD_INPUT {
            "standard input".to_owned()
        } else {
            say::visible(&file.to_string_lossy())
        }
    });
    let loaded = load::both(files, &names, &pair.inputs)?;
    let [first, second] = loaded.files;
    let useless = fit::useless(&pair.inputs, [&first.layout, &second.layout]);
    if !useless.is_empty() {
        return Err(Failure {
            code: exit::WRONG_ARGUMENTS,
            text: say::useless(&names, &useless),
        });
    }
    let tables = say::told_apart(&names, [&first.layout, &second.layout]);
    // Who compares two sheets of one workbook knows that it is one file.
    let identical = loaded.identical && tables == names;
    let names = tables;
    let comparison = Comparison {
        first,
        second,
        identical,
    };
    let outcome = finish(&comparison, &pair.spec).map_err(|stop| match stop {
        Stop::Settings(refusal) => Failure {
            code: exit::WRONG_ARGUMENTS,
            text: say::wrong_settings(&names, &comparison, &refusal),
        },
        Stop::Unbalanced(Unbalanced(sums)) => Failure {
            code: exit::OUR_MISTAKE,
            text: say::unbalanced(&sums),
        },
    })?;
    let code = if outcome.differs() {
        exit::DIFFERENT
    } else {
        exit::SAME
    };
    let one_file = identical && lead_to_one_file(files);
    let mut notes = String::new();
    let text = match (pair.items, &outcome.items) {
        (None, _) => say::result(&names, &comparison, &outcome, one_file),
        (Some(group), Some(items)) => {
            say::notes(&mut notes, &names, &comparison, &outcome, one_file);
            say::items(&outcome, items, group, stdout().is_terminal())
        }
        (Some(_), None) => {
            return Err(Failure {
                code: exit::WRONG_ARGUMENTS,
                text: say::NOT_LISTS.to_owned(),
            });
        }
    };
    let notes = notes.trim().to_owned();
    Ok(Answer { text, notes, code })
}

fn finish(comparison: &Comparison, spec: &CompareSpec) -> Result<Outcome, Stop> {
    let mut work = comparison.start(spec).map_err(Stop::Settings)?;
    loop {
        match work.step()? {
            Progress::More(next) => work = *next,
            Progress::Done(outcome) => return Ok(*outcome),
        }
    }
}

/// Also through a link or another way to write the path.
fn lead_to_one_file(files: &[OsString; 2]) -> bool {
    if files.iter().any(|file| file == STANDARD_INPUT) {
        return false;
    }
    let [first, second] = files.each_ref().map(std::fs::canonicalize);
    matches!((first, second), (Ok(first), Ok(second)) if first == second)
}
