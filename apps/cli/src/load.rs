//! Reading both files, piece by piece, so that neither is in memory next to its table.

use std::ffi::OsString;
use std::io::{self, Cursor, IsTerminal, Read, Seek};
use std::panic::resume_unwind;
use std::{fs, thread};

use compare_engine::{File, InputSpec, Read as Pass, ReadProblem, Reading, Step};

use crate::args::STANDARD_INPUT;
use crate::exit::Failure;
use crate::{complain, exit, say};

const PIECE: usize = 256 << 10;

pub struct Loaded {
    pub files: [File; 2],
    /// Byte for byte.
    pub identical: bool,
}

enum Trouble {
    System(io::Error),
    Content(ReadProblem),
    /// Another program wrote to the file, so what was read may be half old and half new.
    Changed,
}

/// Bytes that can be read more than once.
enum Source {
    Disk {
        file: fs::File,
        before: fs::Metadata,
    },
    /// What comes from another program comes once, so it is kept.
    Kept(Cursor<Vec<u8>>),
}

/// # Errors
/// Why a file cannot be read, for each of them.
pub fn both(
    files: &[OsString; 2],
    names: &[String; 2],
    inputs: &[InputSpec; 2],
) -> Result<Loaded, Failure> {
    let told = |i: usize, trouble| {
        let mut code = exit::NOT_READ;
        let text = match trouble {
            Trouble::System(e) => say::not_opened(&names[i], files[i].as_ref(), &e),
            Trouble::Changed => say::changed(&names[i]),
            Trouble::Content(problem) => {
                if is_question(&problem) {
                    code = exit::WRONG_ARGUMENTS;
                }
                say::not_read(&names[i], i, &problem)
            }
        };
        Failure { code, text }
    };
    let failed = |i, e| told(i, Trouble::System(e));
    // A file that is not there is told before anybody types a list.
    let opened = for_both([0, 1], |i| {
        let is_file = files[i] != STANDARD_INPUT;
        let source = is_file.then(|| Source::open(&files[i])).transpose();
        source.map_err(|e| failed(i, e))
    })?;
    let [first, second] = opened;
    let given = |i: usize, source: Option<Source>| match source {
        Some(source) => Ok(source),
        None => Source::standard_input().map_err(|e| failed(i, e)),
    };
    let mut sources = [given(0, first)?, given(1, second)?];
    // When this fails, reading fails too, and then it is known which file it was.
    let identical = are_identical(&mut sources).unwrap_or(false);
    let [first, second] = sources;
    let files = for_both([(0, first), (1, second)], |(i, source)| {
        read(source, &inputs[i]).map_err(|trouble| told(i, trouble))
    })?;
    Ok(Loaded { files, identical })
}

/// Whether the file is good, and an option answers what is not clear.
const fn is_question(problem: &ReadProblem) -> bool {
    matches!(
        problem,
        ReadProblem::UnclearSeparator { .. }
            | ReadProblem::NoHeader { .. }
            | ReadProblem::UnclearSheet { .. }
            | ReadProblem::NoSuchSheet { .. }
            | ReadProblem::NotAList { .. }
    )
}

/// Does the same with both files at once. When both fail, both reasons are told, and the higher
/// code wins: a file that cannot be read is worse than a question about one.
fn for_both<T: Send, R: Send>(
    items: [T; 2],
    work: impl Fn(T) -> Result<R, Failure> + Sync,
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
        (Err(first), Err(second)) => Err(Failure {
            code: first.code.max(second.code),
            text: first.text + "\n" + &second.text,
        }),
        (Err(problem), _) | (_, Err(problem)) => Err(problem),
    }
}

fn read(mut source: Source, spec: &InputSpec) -> Result<File, Trouble> {
    let answer = read_all(&mut source, spec);
    if source.has_changed().map_err(Trouble::System)? {
        return Err(Trouble::Changed);
    }
    answer
}

fn read_all(source: &mut Source, spec: &InputSpec) -> Result<File, Trouble> {
    let mut piece = vec![0; PIECE];
    let mut reading = Reading::new(spec.clone());
    loop {
        source.rewind().map_err(Trouble::System)?;
        loop {
            let length = source.fill(&mut piece).map_err(Trouble::System)?;
            let answer = reading.take(&piece[..length]).map_err(Trouble::Content)?;
            if length < PIECE || answer == Step::Done {
                break;
            }
        }
        loop {
            match reading.end().map_err(Trouble::Content)? {
                Pass::Working(next) => reading = next,
                Pass::Again(next) => {
                    reading = next;
                    break;
                }
                Pass::Done(file) => return Ok(file),
            }
        }
    }
}

fn are_identical([first, second]: &mut [Source; 2]) -> io::Result<bool> {
    if first.size() != second.size() {
        return Ok(false);
    }
    let mut pieces = [vec![0; PIECE], vec![0; PIECE]];
    loop {
        let [a, b] = &mut pieces;
        let lengths = (first.fill(a)?, second.fill(b)?);
        if lengths.0 != lengths.1 || a[..lengths.0] != b[..lengths.1] {
            return Ok(false);
        }
        if lengths.0 < PIECE {
            return Ok(true);
        }
    }
}

impl Source {
    fn open(path: &OsString) -> io::Result<Self> {
        let file = fs::File::open(path)?;
        let before = file.metadata()?;
        if before.is_file() {
            return Ok(Self::Disk { file, before });
        }
        Self::keep(file)
    }

    fn keep(mut from: impl Read) -> io::Result<Self> {
        let mut bytes = Vec::new();
        from.read_to_end(&mut bytes)?;
        Ok(Self::Kept(Cursor::new(bytes)))
    }

    /// What another program writes, or what somebody types or pastes.
    fn standard_input() -> io::Result<Self> {
        let input = io::stdin();
        if input.is_terminal() {
            complain(say::TYPE_THE_LIST);
        }
        Self::keep(input.lock())
    }

    fn size(&self) -> u64 {
        match self {
            Self::Disk { before, .. } => before.len(),
            Self::Kept(bytes) => bytes.get_ref().len() as u64,
        }
    }

    fn rewind(&mut self) -> io::Result<()> {
        match self {
            Self::Disk { file, .. } => file.rewind(),
            Self::Kept(bytes) => bytes.rewind(),
        }
    }

    /// Fills the whole piece, unless the file ends before.
    fn fill(&mut self, piece: &mut [u8]) -> io::Result<usize> {
        let mut filled = 0;
        while filled < piece.len() {
            let answer = match self {
                Self::Disk { file, .. } => file.read(&mut piece[filled..]),
                Self::Kept(bytes) => bytes.read(&mut piece[filled..]),
            };
            match answer {
                Ok(0) => break,
                Ok(length) => filled += length,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(filled)
    }

    fn has_changed(&self) -> io::Result<bool> {
        let Self::Disk { file, before } = self else {
            return Ok(false);
        };
        let now = file.metadata()?;
        // Some disks do not keep the time, and then the size has to be enough.
        Ok(now.len() != before.len() || now.modified().ok() != before.modified().ok())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;

    use super::*;

    #[test]
    fn a_file_that_grows_while_it_is_read_is_refused() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/growing.csv");
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(&path, "a,b\n1,2\n").expect("a file");
        let open = || Source::open(&path.clone().into_os_string()).expect("a file");
        assert!(read(open(), &InputSpec::default()).is_ok());
        let source = open();
        let mut other = fs::File::options().append(true).open(&path).expect("open");
        other.write_all(b"3,4\n").expect("written");
        drop(other);
        let answer = read(source, &InputSpec::default());
        assert!(matches!(answer, Err(Trouble::Changed)));
        fs::remove_file(&path).expect("removed");
    }

    #[test]
    fn identical_means_every_byte() {
        let long = vec![b'x'; PIECE * 2 + 5];
        let mut other = long.clone();
        other[PIECE + 1] = b'y';
        let kept = |bytes: &[u8]| Source::Kept(Cursor::new(bytes.to_vec()));
        for (a, b, same) in [
            (&long[..], &long[..], true),
            (&long, &other, false),
            (&long[..PIECE], &long[..PIECE], true),
            (&long, &long[1..], false),
            (&[], &[], true),
        ] {
            let answer = are_identical(&mut [kept(a), kept(b)]).expect("in memory");
            assert_eq!(answer, same, "{} and {}", a.len(), b.len());
        }
    }
}
