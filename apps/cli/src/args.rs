//! What the person asked for, read from the arguments and nothing else.

use std::ffi::OsString;

use compare_engine::CompareSpec;

use crate::closest::closest;

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Help,
    Version,
    License,
    Compare {
        files: [OsString; 2],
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
    /// `--key` without a name after it.
    NoValue { option: &'static str },
    /// A name that is not valid text, so no column can have it.
    NotText { option: &'static str, given: String },
    /// `--version` or `--license` next to files or their settings.
    NotAlone { option: &'static str },
    /// A word kept for a command of a later version.
    Reserved { word: &'static str },
    /// Not two files.
    Files { given: usize },
}

const KEY: &str = "--key";
const VERSION: &str = "--version";
const LICENSE: &str = "--license";
/// Every option by its long name. The help has to describe each of them.
pub const OPTIONS: [&str; 4] = [KEY, "--help", VERSION, LICENSE];
/// Words that will be commands. They are taken from the first version on, so that a script
/// comparing a file with such a name does not change its meaning later.
const RESERVED: [&str; 3] = ["add-columns", "check", "chars"];

#[derive(Default)]
struct Seen {
    help: bool,
    alone: Option<&'static str>,
    files: Vec<OsString>,
    key: Vec<String>,
    mistakes: Vec<Mistake>,
}

/// # Errors
/// Everything there is to correct, not only the first thing.
pub fn read(args: Vec<OsString>) -> Result<Request, Vec<Mistake>> {
    if args.is_empty() {
        return Ok(Request::Help);
    }
    let seen = Seen::from(args);
    let nothing_else = seen.files.is_empty() && seen.key.is_empty();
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
            Ok(Request::Compare { files, spec })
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
            match &*text {
                "--help" | "-h" => seen.help = true,
                VERSION | "-V" => seen.alone = Some(VERSION),
                LICENSE => seen.alone = Some(LICENSE),
                // What follows is a file, also when its name starts with a hyphen.
                "--" => seen.files.extend(args.by_ref()),
                KEY => {
                    let is_option = |a: &OsString| a.to_str().is_some_and(|a| OPTIONS.contains(&a));
                    match args.next_if(|a| !is_option(a)) {
                        Some(name) => seen.key(name.into_string()),
                        None => seen.mistakes.push(Mistake::NoValue { option: KEY }),
                    }
                }
                other => match other.strip_prefix("--key=") {
                    // Lossy text and valid text differ only when the argument is not valid.
                    Some(name) if arg.to_str().is_some() => seen.key(Ok(name.to_owned())),
                    Some(_) => seen.key(Err(arg)),
                    None if other.starts_with('-') => seen.mistakes.push(Mistake::Unknown {
                        given: other.to_owned(),
                        meant: closest(other.split('=').next().unwrap_or(other), OPTIONS),
                    }),
                    None => seen.file(arg),
                },
            }
        }
        seen
    }

    fn key(&mut self, name: Result<String, OsString>) {
        match name {
            Ok(name) => self.key.push(name),
            Err(given) => self.mistakes.push(Mistake::NotText {
                option: KEY,
                given: given.to_string_lossy().into_owned(),
            }),
        }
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
                Ok(Request::Compare { files, spec }) => {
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
