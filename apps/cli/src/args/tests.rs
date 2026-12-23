use super::*;
use compare_engine::{DateOrder, DecimalSign, Notation};
use proptest::prelude::*;

fn ask(args: &[&str]) -> Result<Request, Vec<Mistake>> {
    read(args.iter().map(OsString::from).collect())
}

fn compare(files: [&str; 2], key: &[&str]) -> Result<Request, Vec<Mistake>> {
    let key = key.iter().map(ToString::to_string).collect();
    Ok(Request::Compare {
        files: files.map(OsString::from),
        inputs: [InputSpec::default(); 2],
        spec: CompareSpec {
            key,
            ..CompareSpec::default()
        },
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
fn how_numbers_and_dates_are_written() {
    let notation = |args: &[&str]| match ask(&[&["a", "b"], args].concat()) {
        Ok(Request::Compare { spec, .. }) => Ok(spec.notation),
        Ok(other) => panic!("{other:?}"),
        Err(mistakes) => Err(mistakes),
    };
    let args = ["--decimal=comma", "--dates", "second=month-first"];
    let expected = Notation {
        exact: false,
        decimal: [Some(DecimalSign::Comma); 2],
        dates: [None, Some(DateOrder::MonthFirst)],
    };
    assert_eq!(notation(&args), Ok(expected));
    let exact = Notation {
        exact: true,
        ..Notation::default()
    };
    assert_eq!(notation(&[EXACT]), Ok(exact));
    // `--exact` does not read numbers and dates, so nobody can mean both.
    let both = |option| Mistake::NotWithExact { option };
    let args = [&[EXACT][..], &args].concat();
    assert_eq!(notation(&args), Err(vec![both(DECIMAL), both(DATES)]));
}

#[test]
fn one_column_with_two_names() {
    let args = [
        "--same-column",
        "Price",
        "-a=b",
        "a",
        "b",
        "--same-column",
        "",
        "x",
    ];
    let Ok(Request::Compare { spec, files, .. }) = ask(&args) else {
        panic!("{:?}", ask(&args));
    };
    let names = [["Price", "-a=b"], ["", "x"]].map(|names| names.map(ToString::to_string));
    assert_eq!(spec.same_columns, names);
    assert_eq!(files, ["a", "b"]);
    for args in [
        &["a", "b", "--same-column", "Price"][..],
        &["a", "b", "--same-column=Price", "--key", "x"],
        &["a", "b", "--same-column", "--key", "x"],
        &["a", "b", "--same-column", "Price", "--key=x"],
        &["--same-column", "Price", "--", "a", "b"],
    ] {
        assert_eq!(ask(args), Err(vec![Mistake::NotTwoNames]), "{args:?}");
    }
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
    assert_eq!(
        ask(&["--key", "--", "a", "b"]),
        Err(vec![Mistake::NoValue { option: "--key" }])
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

/// A plain second reading of the arguments: every word is either a mark or ends up somewhere.
fn words(files: &[OsString; 2], spec: &CompareSpec) -> usize {
    files.len() + spec.key.len() + spec.same_columns.len() * 2
}

proptest! {
    #[test]
    fn any_arguments_are_answered(args in proptest::collection::vec(
        prop_oneof![
            Just("--key".to_owned()), Just("--key=".to_owned()), Just("--".to_owned()),
            Just("-V".to_owned()), Just("check".to_owned()), ".{0,8}", "-.{0,8}",
            Just("--same-column".to_owned()), Just("--exact".to_owned()),
            Just("--decimal=point".to_owned()), Just("--dates=second=day-first".to_owned()),
        ],
        0..9,
    )) {
        match read(args.iter().map(OsString::from).collect()) {
            // Nothing the person wrote may get lost.
            Ok(Request::Compare { files, spec, .. }) => {
                let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
                let options = ["--key", SAME_COLUMN, EXACT, "--decimal=point", "--dates=second=day-first"];
                let marks = args[..end].iter().filter(|a| options.contains(&a.as_str())).count()
                    + usize::from(end < args.len());
                prop_assert_eq!(words(&files, &spec) + marks, args.len());
            }
            Ok(_) => {}
            Err(mistakes) => prop_assert!(!mistakes.is_empty()),
        }
    }
}
