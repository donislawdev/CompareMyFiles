use super::*;
use compare_engine::{Allowed, DateOrder, DecimalSign, Distance, Header, Notation};
use proptest::prelude::*;

fn ask(args: &[&str]) -> Result<Request, Vec<Mistake>> {
    read(args.iter().map(OsString::from).collect())
}

fn compare(files: [&str; 2], key: &[&str]) -> Result<Request, Vec<Mistake>> {
    let key = key.iter().map(ToString::to_string).collect();
    Ok(Request::Compare(Box::new(Pair {
        files: files.map(OsString::from),
        inputs: <[InputSpec; 2]>::default(),
        spec: CompareSpec {
            rows: RowsBy::Key(key),
            ..CompareSpec::default()
        },
        items: None,
    })))
}

/// The files to compare, and how.
fn pair(args: &[&str]) -> Result<Pair, Vec<Mistake>> {
    match ask(args)? {
        Request::Compare(pair) => Ok(*pair),
        other => panic!("{other:?}"),
    }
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
    let inputs = pair(&args).expect("correct").inputs;
    let separators = inputs.each_ref().map(|input| input.separator);
    assert_eq!(separators, [Some(b';'); 2]);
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
    let notation =
        |args: &[&str]| pair(&[&["a", "b"], args].concat()).map(|pair| pair.spec.notation);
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
fn what_counts_as_the_same_value() {
    let allowed = |args: &[&str]| pair(&[&["a", "b"], args].concat()).map(|pair| pair.spec.allowed);
    let args = [
        IGNORE_CASE,
        IGNORE_ZEROS,
        "--empty",
        "NULL",
        "--empty=--",
        "--empty",
        "-",
        "--tolerance=0.01",
    ];
    let expected = Allowed {
        case: true,
        zeros: true,
        empty_words: ["NULL", "--", "-"].map(str::to_owned).to_vec(),
        distance: Distance::read("0.01"),
    };
    assert!(expected.distance.is_some());
    assert_eq!(allowed(&args), Ok(expected));
    let both = |option| Mistake::NotWithExact { option };
    let all = [IGNORE_CASE, IGNORE_ZEROS, TOLERANCE, EMPTY].map(both);
    let all = all.into_iter().collect();
    assert_eq!(allowed(&[&args[..], &[EXACT]].concat()), Err(all));
    for (option, given) in [
        (EMPTY, " "),
        (TOLERANCE, "-1"),
        (TOLERANCE, "1%"),
        (TOLERANCE, "0,01"),
        (TOLERANCE, "first=1"),
    ] {
        let given = given.to_owned();
        let args = [option, given.as_str()];
        let wrong = Mistake::WrongValue {
            option,
            given: given.clone(),
        };
        assert_eq!(allowed(&args), Err(vec![wrong]));
    }
    let twice = Mistake::Twice { option: TOLERANCE };
    assert_eq!(allowed(&[TOLERANCE, "1", TOLERANCE, "2"]), Err(vec![twice]));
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
    let Pair { spec, files, .. } = pair(&args).expect("correct");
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
        ask(&["--versoin", "-5"]),
        Err(vec![
            unknown("--versoin", Some("--version")),
            unknown("-5", None),
        ])
    );
}

#[test]
fn lists_have_options_of_their_own() {
    let list = pair(&["-", "b", LIST, "--items", "both"]).expect("correct");
    assert_eq!(list.inputs.map(|input| input.is_list), [true; 2]);
    assert_eq!(
        (list.items, &list.files[0]),
        (Some(Group::Both), &"-".into())
    );
    let wrong = |option| Mistake::NotWithList { option };
    let args = [
        "a",
        "b",
        LIST,
        "--separator=tab",
        "--header-row=second=4",
        "--ignore-column=Note",
        "--key=Id",
        "--empty=x",
        "--tolerance=1",
        SAME_COLUMN,
        "c",
        "d",
    ];
    let all = [
        KEY,
        SAME_COLUMN,
        IGNORE_COLUMN,
        HEADER_ROW,
        TOLERANCE,
        EMPTY,
        SEPARATOR,
    ];
    let all = all.map(wrong);
    assert_eq!(ask(&args), Err(all.into_iter().collect()));
    for (args, mistake) in [
        (["-", "-", LIST], Mistake::OneInput),
        (["a", "b", "--items"], Mistake::NoValue { option: ITEMS }),
        (
            ["a", "b", "--items=all"],
            Mistake::WrongValue {
                option: ITEMS,
                given: "all".into(),
            },
        ),
    ] {
        assert_eq!(ask(&args), Err(vec![mistake]));
    }
    let twice = ask(&["a", "b", "--items=first", "--items=first"]);
    assert_eq!(twice, Err(vec![Mistake::Twice { option: ITEMS }]));
}

#[test]
fn rows_are_matched_by_a_key_or_by_their_order() {
    let by_order = pair(&["a", "b", IN_ORDER, "--same-column", "c", "d"]).expect("correct");
    assert_eq!(by_order.spec.rows, RowsBy::Order);
    for args in [
        &["a", "b", "--key=x", IN_ORDER, "--key=y"][..],
        &["a", "b", IN_ORDER, IN_ORDER, "--key", "x"],
    ] {
        assert_eq!(ask(args), Err(vec![Mistake::KeyAndOrder]));
    }
    let list = ask(&["a", "b", IN_ORDER, LIST]);
    let expected = Mistake::NotWithList { option: IN_ORDER };
    assert_eq!(list, Err(vec![expected]));
    assert_eq!(
        ask(&["a", "b", "--order"]),
        Err(vec![unknown("--order", None)])
    );
}

#[test]
fn where_the_names_are_and_which_columns_do_not_count() {
    let args = [
        "a",
        "b",
        "--header-row",
        "first=4",
        "--header-row=second=none",
    ];
    let headers = pair(&args).expect("correct").inputs.map(|i| i.header);
    assert_eq!(headers, [Header::In(4), Header::Absent]);
    let args = ["a", "b", IGNORE_COLUMN, "Note", "--ignore-column=", EXACT];
    let spec = pair(&args).expect("correct").spec;
    assert_eq!(spec.ignored_columns, ["Note", ""]);
    let twice = ask(&["a", "b", "--header-row=1", "--header-row=second=2"]);
    assert_eq!(twice, Err(vec![Mistake::Twice { option: HEADER_ROW }]));
    let meant = ask(&["a", "b", "--header=4"]);
    assert_eq!(meant, Err(vec![unknown("--header=4", Some(HEADER_ROW))]));
}

/// A plain second reading of the arguments: every word is either a mark or ends up somewhere.
fn words(files: &[OsString; 2], spec: &CompareSpec) -> usize {
    files.len() + spec.rows.key().len() + spec.same_columns.len() * 2 + spec.ignored_columns.len()
}

proptest! {
    #[test]
    fn any_arguments_are_answered(args in proptest::collection::vec(
        prop_oneof![
            Just("--key".to_owned()), Just("--key=".to_owned()), Just("--".to_owned()),
            Just("-V".to_owned()), Just("check".to_owned()), ".{0,8}", "-.{0,8}",
            Just("--same-column".to_owned()), Just("--exact".to_owned()),
            Just("--decimal=point".to_owned()), Just("--dates=second=day-first".to_owned()),
            Just(LIST.to_owned()), Just("--items=both".to_owned()), Just("-".to_owned()),
            Just(IGNORE_CASE.to_owned()), Just(IGNORE_ZEROS.to_owned()), Just(IN_ORDER.to_owned()), Just(IGNORE_COLUMN.to_owned()), Just("--ignore-column=".to_owned()), "--header-row=[a-z0-9=]{0,9}", Just("--header-row=second=none".to_owned()), "--sheet=[a-z=]{0,9}", Just("--sheet=second=May".to_owned()), "--empty=[a-z -]{0,3}", "--tolerance=[0-9.,E+-]{0,4}",
        ],
        0..9,
    )) {
        match read(args.iter().map(OsString::from).collect()) {
            // Nothing the person wrote may get lost.
            Ok(Request::Compare(pair)) => {
                let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
                let options = [
                    "--key", SAME_COLUMN, EXACT, IGNORE_CASE, "--decimal=point", "--dates=second=day-first",
                    LIST, "--items=both", IGNORE_ZEROS, IN_ORDER, IGNORE_COLUMN,
                ];
                let is_option = |arg: &&String| {
                    let with_value = ["--empty=", "--tolerance=", "--header-row=", "--sheet="];
                    options.contains(&arg.as_str())
                        || with_value.iter().any(|option| arg.starts_with(option))
                };
                let marks = args[..end].iter().filter(is_option).count() + usize::from(end < args.len());
                prop_assert_eq!(words(&pair.files, &pair.spec) + marks, args.len());
            }
            Ok(_) => {}
            Err(mistakes) => prop_assert!(!mistakes.is_empty()),
        }
    }
}
