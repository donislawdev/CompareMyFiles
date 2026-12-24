//! Asking the engine for a whole answer, the way a window does it piece by piece.

use compare_engine::{
    CompareSpec, Comparison, File, InputSpec, Outcome, PlanProblem, Progress, Read, ReadProblem,
    Reading, Step, Stop,
};

/// Reads bytes cut into pieces of this size.
pub fn read_bytes(bytes: &[u8], spec: InputSpec, size: usize) -> Result<File, ReadProblem> {
    let mut reading = Reading::new(spec);
    loop {
        for piece in bytes.chunks(size) {
            if reading.take(piece)? == Step::Done {
                break;
            }
        }
        match reading.end()? {
            Read::Again(next) => reading = next,
            Read::Done(file) => return Ok(file),
        }
    }
}

/// Two files read the same way. They have to be tables.
pub fn both(files: [&[u8]; 2], spec: InputSpec) -> Comparison {
    let read = |bytes| read_bytes(bytes, spec, 1 << 20).expect("a table");
    let [first, second] = files.map(read);
    Comparison {
        first,
        second,
        identical: files[0] == files[1],
    }
}

/// Two files with commas between the values.
pub fn pair(first: &str, second: &str) -> Comparison {
    let spec = InputSpec {
        encoding: None,
        separator: Some(b','),
        is_list: false,
    };
    let files = both([first.as_bytes(), second.as_bytes()], spec);
    Comparison {
        identical: false,
        ..files
    }
}

/// The result, or every reason why these settings do not fit these files.
pub fn finish(comparison: &Comparison, spec: &CompareSpec) -> Result<Outcome, Vec<PlanProblem>> {
    let mut work = comparison.start(spec).map_err(|refusal| refusal.problems)?;
    loop {
        match work.step() {
            Ok(Progress::More(next)) => work = *next,
            Ok(Progress::Done(outcome)) => return Ok(*outcome),
            Err(Stop::Settings(refusal)) => return Err(refusal.problems),
            Err(Stop::Unbalanced(sums)) => unreachable!("{sums:?}"),
        }
    }
}
