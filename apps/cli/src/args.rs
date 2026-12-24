//! What the person asked for, read from the arguments and nothing else.

mod input;

use std::ffi::OsString;

use compare_engine::{CompareSpec, InputSpec, RowsBy};

use crate::closest::closest;
pub use input::{GROUPS, Group, NO_HEADER, SIGNS};

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Help,
    Version,
    License,
    Compare(Box<Pair>),
}

/// Two files to compare, and how.
#[derive(Debug, PartialEq, Eq)]
pub struct Pair {
    pub files: [OsString; 2],
    pub inputs: [InputSpec; 2],
    pub spec: CompareSpec,
    /// Write only the items of this group.
    pub items: Option<Group>,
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
    /// `--same-column` without both names.
    NotTwoNames,
    /// A value that is not valid text, so no column can have such a name.
    NotText { option: &'static str, given: String },
    /// A value this option does not take, such as an encoding that does not exist.
    WrongValue { option: &'static str, given: String },
    /// Two answers to one question.
    Twice { option: &'static str },
    /// What counts as the same value next to `--exact`, for which only the same text does.
    NotWithExact { option: &'static str },
    /// Two answers to what the rows are matched by.
    KeyAndOrder,
    /// Something about the columns of a table next to `--list`.
    NotWithList { option: &'static str },
    /// Both files are to come from standard input, which has only one end.
    OneInput,
    /// `--version` or `--license` next to files or their settings.
    NotAlone { option: &'static str },
    /// A word kept for a command of a later version.
    Reserved { word: &'static str },
    /// Not two files.
    Files { given: usize },
}

pub const KEY: &str = "--key";
pub const IN_ORDER: &str = "--in-order";
pub const SAME_COLUMN: &str = "--same-column";
pub const IGNORE_COLUMN: &str = "--ignore-column";
pub const HEADER_ROW: &str = "--header-row";
pub const SHEET: &str = "--sheet";
pub const SEPARATOR: &str = "--separator";
pub const ENCODING: &str = "--encoding";
pub const DECIMAL: &str = "--decimal";
pub const DATES: &str = "--dates";
pub const EXACT: &str = "--exact";
pub const IGNORE_CASE: &str = "--ignore-case";
pub const IGNORE_ZEROS: &str = "--ignore-zeros";
pub const LIST: &str = "--list";
pub const ITEMS: &str = "--items";
pub const EMPTY: &str = "--empty";
pub const TOLERANCE: &str = "--tolerance";
const VERSION: &str = "--version";
const LICENSE: &str = "--license";
/// In place of a file: what another program writes, or what somebody pastes.
pub const STANDARD_INPUT: &str = "-";
/// Every option by its long name. The help has to describe each of them.
pub const OPTIONS: [&str; 20] = [
    KEY,
    IN_ORDER,
    SAME_COLUMN,
    IGNORE_COLUMN,
    HEADER_ROW,
    SHEET,
    LIST,
    ITEMS,
    IGNORE_CASE,
    IGNORE_ZEROS,
    TOLERANCE,
    EMPTY,
    EXACT,
    DECIMAL,
    DATES,
    SEPARATOR,
    ENCODING,
    "--help",
    VERSION,
    LICENSE,
];
const WITH_VALUE: [&str; 11] = [
    KEY,
    IGNORE_COLUMN,
    HEADER_ROW,
    SHEET,
    ITEMS,
    TOLERANCE,
    EMPTY,
    DECIMAL,
    DATES,
    SEPARATOR,
    ENCODING,
];
/// Words that will be commands. They are taken from the first version on, so that a script
/// comparing a file with such a name does not change its meaning later.
const RESERVED: [&str; 3] = ["add-columns", "check", "chars"];

#[derive(Default)]
struct Seen {
    help: bool,
    alone: Option<&'static str>,
    files: Vec<OsString>,
    spec: CompareSpec,
    inputs: [InputSpec; 2],
    items: Option<Group>,
    mistakes: Vec<Mistake>,
}

/// # Errors
/// Everything there is to correct, not only the first thing.
pub fn read(args: Vec<OsString>) -> Result<Request, Vec<Mistake>> {
    if args.is_empty() {
        return Ok(Request::Help);
    }
    let seen = Seen::from(args);
    let nothing_else = seen.files.is_empty()
        && seen.spec == CompareSpec::default()
        && seen.inputs == <[InputSpec; 2]>::default()
        && seen.items.is_none();
    let mut mistakes = seen.mistakes;
    mistakes.extend(input::not_with_exact(&seen.spec));
    mistakes.extend(input::not_with_list(&seen.spec, &seen.inputs));
    if seen
        .files
        .iter()
        .filter(|file| *file == STANDARD_INPUT)
        .count()
        > 1
    {
        mistakes.push(Mistake::OneInput);
    }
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
        Ok(files) if mistakes.is_empty() => Ok(Request::Compare(Box::new(Pair {
            files,
            inputs: seen.inputs,
            spec: seen.spec,
            items: seen.items,
        }))),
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
        let mut in_order = false;
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            let (name, joined) = match text.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (&*text, None),
            };
            if let Some(option) = WITH_VALUE.into_iter().find(|option| *option == name) {
                match joined {
                    // Lossy text and valid text differ only when the argument is not valid.
                    Some(value) if arg.to_str().is_some() => {
                        seen.value(option, Ok(value.to_owned()));
                    }
                    Some(_) => seen.value(option, Err(arg)),
                    None => match args.next_if(is_value) {
                        Some(value) => seen.value(option, value.into_string()),
                        None => seen.mistakes.push(Mistake::NoValue { option }),
                    },
                }
                continue;
            }
            if name == SAME_COLUMN {
                let names = joined
                    .is_none()
                    .then(|| [args.next_if(is_value), args.next_if(is_value)]);
                seen.same_column(names.unwrap_or_default());
                continue;
            }
            match &*text {
                "--help" | "-h" => seen.help = true,
                IN_ORDER => in_order = true,
                EXACT => seen.spec.notation.exact = true,
                IGNORE_CASE => seen.spec.allowed.case = true,
                IGNORE_ZEROS => seen.spec.allowed.zeros = true,
                LIST => seen
                    .inputs
                    .iter_mut()
                    .for_each(|input| input.is_list = true),
                STANDARD_INPUT => seen.file(arg),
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
        if in_order && !seen.spec.rows.key().is_empty() {
            seen.mistakes.push(Mistake::KeyAndOrder);
        } else if in_order {
            seen.spec.rows = RowsBy::Order;
        }
        seen
    }

    fn value(&mut self, option: &'static str, value: Result<String, OsString>) {
        let answer = match value {
            Ok(name) if option == KEY => {
                if let RowsBy::Key(names) = &mut self.spec.rows {
                    names.push(name);
                }
                Ok(())
            }
            Ok(name) if option == IGNORE_COLUMN => {
                self.spec.ignored_columns.push(name);
                Ok(())
            }
            Ok(value) if option == ITEMS => input::group(&mut self.items, value),
            Ok(value) if [EMPTY, TOLERANCE].contains(&option) => {
                input::allow(&mut self.spec.allowed, option, value)
            }
            Ok(value) => {
                let notation = &mut self.spec.notation;
                input::set(&mut self.inputs, notation, option, &value)
            }
            Err(given) => Err(Mistake::NotText {
                option,
                given: given.to_string_lossy().into_owned(),
            }),
        };
        self.mistakes.extend(answer.err());
    }

    fn same_column(&mut self, names: [Option<OsString>; 2]) {
        let [Some(first), Some(second)] = names else {
            return self.mistakes.push(Mistake::NotTwoNames);
        };
        match (first.into_string(), second.into_string()) {
            (Ok(first), Ok(second)) => self.spec.same_columns.push([first, second]),
            (first, second) => {
                let wrong = [first, second].into_iter().filter_map(Result::err);
                self.mistakes.extend(wrong.map(|given| Mistake::NotText {
                    option: SAME_COLUMN,
                    given: given.to_string_lossy().into_owned(),
                }));
            }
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

/// Whether this can stand after an option, and is not the next option or the sign before files.
/// A column with a name like that can still be given as `--key=--help`.
fn is_value(arg: &OsString) -> bool {
    arg.to_str().is_none_or(|arg| {
        let name = arg.split_once('=').map_or(arg, |(name, _)| name);
        arg != "--" && !OPTIONS.contains(&name)
    })
}

#[cfg(test)]
mod tests;
