//! What the person asked for, read from the arguments and nothing else.

mod input;

use std::ffi::OsString;

use compare_engine::{CompareSpec, InputSpec};

use crate::closest::closest;
pub use input::SIGNS;

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Help,
    Version,
    License,
    Compare {
        files: [OsString; 2],
        inputs: [InputSpec; 2],
        spec: CompareSpec,
    },
}

/// Something to correct in the arguments.
#[derive(Debug, PartialEq, Eq)]
pub enum Mistake {
    Unknown {
        given: String,
        meant: Option<&'static str>,
    },
    /// An option without what belongs after it.
    NoValue { option: &'static str },
    /// A value that is not valid text, so no column can have such a name.
    NotText { option: &'static str, given: String },
    /// A separator or an encoding that does not exist.
    WrongValue { option: &'static str, given: String },
    /// Two answers about the same file.
    Twice { option: &'static str },
    /// `--version` or `--license` next to files or their settings.
    NotAlone { option: &'static str },
    /// A word kept for a command of a later version.
    Reserved { word: &'static str },
    /// Not two files.
    Files { given: usize },
}

const KEY: &str = "--key";
pub const SEPARATOR: &str = "--separator";
pub const ENCODING: &str = "--encoding";
const VERSION: &str = "--version";
const LICENSE: &str = "--license";
/// Every option by its long name. The help has to describe each of them.
pub const OPTIONS: [&str; 6] = [KEY, SEPARATOR, ENCODING, "--help", VERSION, LICENSE];
const WITH_VALUE: [&str; 3] = [KEY, SEPARATOR, ENCODING];
/// Words that will be commands. They are taken from the first version on, so that a script
/// comparing a file with such a name does not change its meaning later.
const RESERVED: [&str; 3] = ["add-columns", "check", "chars"];

#[derive(Default)]
struct Seen {
    help: bool,
    alone: Option<&'static str>,
    files: Vec<OsString>,
    key: Vec<String>,
    inputs: [InputSpec; 2],
    mistakes: Vec<Mistake>,
}

/// # Errors
/// Everything there is to correct, not only the first thing.
pub fn read(args: Vec<OsString>) -> Result<Request, Vec<Mistake>> {
    if args.is_empty() {
        return Ok(Request::Help);
    }
    let seen = Seen::from(args);
    let nothing_else =
        seen.files.is_empty() && seen.key.is_empty() && seen.inputs == [InputSpec::default(); 2];
    let mut mistakes = seen.mistakes;
    if seen.help && mistakes.is_empty() {
        return Ok(Request::Help);
    }
    if let Some(option) = seen.alone {
        if !nothing_else {
            mistakes.push(Mistake::NotAlone { option });
        }
        let request = if option == VERSION {
            Request::Version
        } else {
            Request::License
        };
        return if mistakes.is_empty() {
            Ok(request)
        } else {
            Err(mistakes)
        };
    }
    // The value of an unknown option looks like one more file, so then the number says nothing.
    let unknown = mistakes
        .iter()
        .any(|m| matches!(m, Mistake::Unknown { .. }));
    match <[OsString; 2]>::try_from(seen.files) {
        Ok(files) if mistakes.is_empty() => {
            let spec = CompareSpec { key: seen.key };
            let inputs = seen.inputs;
            Ok(Request::Compare {
                files,
                inputs,
                spec,
            })
        }
        Err(files) if !unknown => {
            mistakes.push(Mistake::Files { given: files.len() });
            Err(mistakes)
        }
        _ => Err(mistakes),
    }
}

impl Seen {
    fn from(args: Vec<OsString>) -> Self {
        let mut seen = Self::default();
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            let (name, joined) = match text.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (&*text, None),
            };
            if let Some(option) = WITH_VALUE.into_iter().find(|option| *option == name) {
                let is_option = |a: &OsString| a.to_str().is_some_and(|a| OPTIONS.contains(&a));
                match joined {
                    // Lossy text and valid text differ only when the argument is not valid.
                    Some(value) if arg.to_str().is_some() => {
                        seen.value(option, Ok(value.to_owned()));
                    }
                    Some(_) => seen.value(option, Err(arg)),
                    None => match args.next_if(|a| !is_option(a)) {
                        Some(value) => seen.value(option, value.into_string()),
                        None => seen.mistakes.push(Mistake::NoValue { option }),
                    },
                }
                continue;
            }
            match &*text {
                "--help" | "-h" => seen.help = true,
                VERSION | "-V" => seen.alone = Some(VERSION),
                LICENSE => seen.alone = Some(LICENSE),
                // What follows is a file, also when its name starts with a hyphen.
                "--" => seen.files.extend(args.by_ref()),
                other if other.starts_with('-') => seen.mistakes.push(Mistake::Unknown {
                    given: other.to_owned(),
                    meant: closest(name, OPTIONS),
                }),
                _ => seen.file(arg),
            }
        }
        seen
    }

    fn value(&mut self, option: &'static str, value: Result<String, OsString>) {
        let answer = match value {
            Ok(name) if option == KEY => {
                self.key.push(name);
                Ok(())
            }
            Ok(value) => input::set(&mut self.inputs, option, &value),
            Err(given) => Err(Mistake::NotText {
                option,
                given: given.to_string_lossy().into_owned(),
            }),
        };
        self.mistakes.extend(answer.err());
    }

    fn file(&mut self, name: OsString) {
        if self.files.is_empty()
            && let Some(word) = RESERVED.into_iter().find(|word| name == *word)
        {
            self.mistakes.push(Mistake::Reserved { word });
        }
        self.files.push(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ask(args: &[&str]) -> Result<Request, Vec<Mistake>> {
        read(args.iter().map(OsString::from).collect())
    }

    fn compare(files: [&str; 2], key: &[&str]) -> Result<Request, Vec<Mistake>> {
        let key = key.iter().map(ToString::to_string).collect();
        Ok(Request::Compare {
            files: files.map(OsString::from),
            inputs: [InputSpec::default(); 2],
            spec: CompareSpec { key },
        })
    }

    fn unknown(given: &str, meant: Option<&'static str>) -> Mistake {
        Mistake::Unknown {
            given: given.into(),
            meant,
        }
    }

    #[test]
    fn requests() {
        assert_eq!(ask(&[]), Ok(Request::Help));
        assert_eq!(ask(&["-h"]), Ok(Request::Help));
        assert_eq!(ask(&["a.csv", "--help"]), Ok(Request::Help));
        assert_eq!(ask(&["--version"]), Ok(Request::Version));
        assert_eq!(ask(&["--license"]), Ok(Request::License));
        assert_eq!(ask(&["a", "b"]), compare(["a", "b"], &[]));
        assert_eq!(
            ask(&["--key", "Id", "a", "--key=Year, month", "b", "--key", "-5"]),
            compare(["a", "b"], &["Id", "Year, month", "-5"])
        );
        assert_eq!(
            ask(&["--key=x", "--", "-a", "--key"]),
            compare(["-a", "--key"], &["x"])
        );
        // Only the first word can be a command.
        assert_eq!(
            ask(&["./check", "check"]),
            compare(["./check", "check"], &[])
        );
    }

    #[test]
    fn how_the_files_are_written() {
        let args = ["a", "--separator", ";", "b", "--encoding=second=latin2"];
        let Ok(Request::Compare { inputs, .. }) = ask(&args) else {
            panic!("{:?}", ask(&args));
        };
        assert_eq!(inputs.map(|input| input.separator), [Some(b';'); 2]);
        assert_eq!(
            inputs.map(|input| input.encoding.map(compare_engine::Encoding::name)),
            [None, Some("ISO-8859-2")]
        );
        let wrong = |option, given: &str| Mistake::WrongValue {
            option,
            given: given.into(),
        };
        assert_eq!(
            ask(&[
                "--separator=no",
                "--encoding",
                "klingon",
                "a",
                "b",
                "--separator"
            ]),
            Err(vec![
                wrong(SEPARATOR, "no"),
                wrong(ENCODING, "klingon"),
                Mistake::NoValue { option: SEPARATOR },
            ])
        );
        let option = VERSION;
        assert_eq!(
            ask(&["--separator=tab", VERSION]),
            Err(vec![Mistake::NotAlone { option }])
        );
    }

    #[test]
    fn mistakes_are_all_named_at_once() {
        assert_eq!(
            ask(&["check", "--kye", "Id", "--colour", "--key"]),
            Err(vec![
                Mistake::Reserved { word: "check" },
                unknown("--kye", Some("--key")),
                unknown("--colour", None),
                Mistake::NoValue { option: "--key" },
            ])
        );
        assert_eq!(ask(&["a"]), Err(vec![Mistake::Files { given: 1 }]));
        assert_eq!(
            ask(&["a", "b", "c"]),
            Err(vec![Mistake::Files { given: 3 }])
        );
        assert_eq!(
            ask(&["--key", "--help"]),
            Err(vec![
                Mistake::NoValue { option: "--key" },
                Mistake::Files { given: 0 },
            ])
        );
        assert_eq!(
            ask(&["--version", "a"]),
            Err(vec![Mistake::NotAlone {
                option: "--version"
            }])
        );
        assert_eq!(
            ask(&["--versoin", "-"]),
            Err(vec![
                unknown("--versoin", Some("--version")),
                unknown("-", None),
            ])
        );
    }

    proptest! {
        #[test]
        fn any_arguments_are_answered(args in proptest::collection::vec(
            prop_oneof![
                Just("--key".to_owned()), Just("--key=".to_owned()), Just("--".to_owned()),
                Just("-V".to_owned()), Just("check".to_owned()), ".{0,8}", "-.{0,8}",
            ],
            0..7,
        )) {
            match read(args.iter().map(OsString::from).collect()) {
                // Nothing the person wrote may get lost.
                Ok(Request::Compare { files, spec, .. }) => {
                    let split = args.iter().filter(|a| *a == "--key").count();
                    let ends = args.iter().position(|a| a == "--");
                    let after = ends.map_or(0, |at| args[at..].iter().filter(|a| *a == "--key").count());
                    let marks = split - after + usize::from(ends.is_some());
                    prop_assert!(files.len() + spec.key.len() + marks >= args.len());
                }
                Ok(_) => {}
                Err(mistakes) => prop_assert!(!mistakes.is_empty()),
            }
        }
    }
}
