//! What the person asked for, read from the arguments and nothing else.

use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Help,
    Version,
    License,
    /// Arguments this version does not know, all of them at once.
    Unknown(Vec<OsString>),
}

pub fn read(args: Vec<OsString>) -> Request {
    let known = |a: &OsString| match a.to_str() {
        Some("--help" | "-h") => Some(Request::Help),
        Some("--version" | "-V") => Some(Request::Version),
        Some("--license") => Some(Request::License),
        _ => None,
    };
    let unknown: Vec<OsString> = args
        .iter()
        .filter(|a| known(a).is_none())
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return Request::Unknown(unknown);
    }
    args.iter().find_map(known).unwrap_or(Request::Help)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ask(args: &[&str]) -> Request {
        read(args.iter().map(OsString::from).collect())
    }

    #[test]
    fn known_arguments() {
        assert_eq!(ask(&[]), Request::Help);
        assert_eq!(ask(&["-h"]), Request::Help);
        assert_eq!(ask(&["--version"]), Request::Version);
        assert_eq!(ask(&["--license"]), Request::License);
    }

    #[test]
    fn an_unknown_argument_wins_over_a_known_one() {
        assert_eq!(
            ask(&["--version", "--keys", "a.csv"]),
            Request::Unknown(vec!["--keys".into(), "a.csv".into()])
        );
    }

    proptest! {
        #[test]
        fn any_text_is_answered(args in proptest::collection::vec(".*", 0..6)) {
            let named = ["--help", "-h", "--version", "-V", "--license"];
            let strange = args.iter().filter(|a| !named.contains(&a.as_str())).count();
            match read(args.iter().map(OsString::from).collect()) {
                Request::Unknown(list) => prop_assert_eq!(list.len(), strange),
                _ => prop_assert_eq!(strange, 0),
            }
        }
    }
}
