//! Which row has the names of the columns, and which columns are left out.

use compare_engine::{
    CompareSpec, Comparison, File, Header, InputSpec, Note, PlanProblem, ReadProblem, RowsBy,
};
use proptest::prelude::*;

use crate::support::{both, finish, pair, read_bytes};

fn read(text: &str, header: Header) -> Result<File, ReadProblem> {
    let spec = InputSpec {
        header,
        ..InputSpec::default()
    };
    read_bytes(text.as_bytes(), &spec, 1 << 20)
}

/// The names, and the rows with the line each of them starts in.
type Shown = (Vec<String>, Vec<(u32, String)>);

fn shown(file: &File) -> Shown {
    let table = &file.table;
    let row = |row| {
        let cells = (0..table.names().len()).map(|column| table.text(column, row));
        (table.line(row), cells.collect::<Vec<_>>().join("|"))
    };
    (table.names().to_vec(), (0..table.rows()).map(row).collect())
}

const REPORT: &str = "Sales, May\n\nId;Price\n1;5,50\n2;6,00\n";

#[test]
fn a_person_says_where_the_names_are() {
    let file = read(REPORT, Header::In(3)).expect("a table");
    let rows = vec![(4, "1|5,50".to_owned()), (5, "2|6,00".to_owned())];
    assert_eq!(shown(&file), (vec!["Id".into(), "Price".into()], rows));
    // The empty line above the header is above the table, so it is not one of its empty rows.
    assert_eq!(file.notes, []);
    let next = |line, next| Err(ReadProblem::NoHeader { line, next });
    for (text, line, problem) in [
        (REPORT, 2, next(2, Some(3))),
        (REPORT, 0, next(0, Some(1))),
        (REPORT, 6, next(6, None)),
        (REPORT, u32::MAX, next(u32::MAX, None)),
        ("", 1, next(1, None)),
        ("sep=;\na;b\n1;2\n", 1, next(1, Some(2))),
        // Only empty values are there.
        ("a;b\n;;\n1;2\n", 2, next(2, Some(3))),
    ] {
        let read = read(text, Header::In(line)).map(|file| shown(&file));
        assert_eq!(read, problem.map(|()| (vec![], vec![])), "{text:?} {line}");
    }
}

#[test]
fn without_names_the_first_row_is_data() {
    for text in ["1,Tea\n2,Milk\n", "sep=,\n1,Tea\n2,Milk\n"] {
        let file = read(text, Header::Absent).expect("a table");
        let (names, rows) = shown(&file);
        assert_eq!(names, ["A", "B"]);
        assert_eq!(
            rows.iter().map(|(_, row)| row).collect::<Vec<_>>(),
            ["1|Tea", "2|Milk"]
        );
        assert_eq!(file.notes, []);
    }
    assert_eq!(read("\n", Header::Absent).err(), Some(ReadProblem::Empty));
}

#[test]
fn a_header_that_nobody_confirmed_is_doubted() {
    let title = |line| vec![Note::TitleAbove { line }];
    let data = |value: &str| {
        vec![Note::DataInHeader {
            value: value.into(),
        }]
    };
    for (text, header, notes) in [
        // No sign splits these rows evenly from the first one.
        (
            "Sales\nMay\nId;Price\n1;5,50\n2;6,00\n",
            Header::First,
            title(3),
        ),
        // Excel writes a title as wide as the table.
        (
            "sep=;\nSales;;\nId;Name;Price\n1;Tea;5,50\n",
            Header::First,
            title(3),
        ),
        ("1,Tea,5.50\n2,Milk,6\n", Header::First, data("5.50")),
        ("1,Tea,5.50\n2,Milk,6\n", Header::In(1), vec![]),
        ("1,Tea,5.50\n2,Milk,6\n", Header::Absent, vec![]),
        ("Id,Name\n1,Tea\n", Header::First, vec![]),
    ] {
        let mut file = read(text, header).expect("a table");
        // A title leaves columns without a name.
        let is_doubt = |note: &Note| !matches!(note, Note::NamelessColumns { .. });
        file.notes.retain(is_doubt);
        assert_eq!(file.notes, notes, "{text:?} {header:?}");
    }
}

/// Two files, each read with a header of its own.
fn compare(texts: [&str; 2], headers: [Header; 2]) -> Comparison {
    let [first, second] = [0, 1].map(|i| read(texts[i], headers[i]).expect("a table"));
    Comparison {
        first,
        second,
        identical: texts[0] == texts[1],
    }
}

#[test]
fn the_same_bytes_read_in_two_ways_are_two_tables() {
    let text = "a,b\n1,2\n3,4\n";
    let key = CompareSpec {
        rows: RowsBy::Key(vec!["a".into()]),
        ..CompareSpec::default()
    };
    let twice = "a,b\n1,2\na,b\n3,4\n5,6\n";
    let files = compare([twice, twice], [Header::In(1), Header::In(3)]);
    let ledger = finish(&files, &key).expect("a result").ledger;
    assert_eq!((ledger.same, ledger.files.map(|f| f.alone)), (2, [2, 0]));
    // Read in the same way they are one table, and then no key is needed.
    let files = compare([text, text], [Header::First; 2]);
    let outcome = finish(&files, &CompareSpec::default()).expect("a result");
    assert!(outcome.plan.key.is_empty() && !outcome.differs());
}

#[test]
fn one_column_below_a_given_header_is_a_table() {
    let texts = ["Plants\nName\nOak\nElm\n", "Plants\nName\nElm\nAsh\n"];
    let is_list = |headers| {
        let files = compare(texts, headers);
        let outcome = finish(&files, &CompareSpec::default());
        outcome.is_ok_and(|outcome| outcome.items.is_some())
    };
    assert!(is_list([Header::First; 2]) && is_list([Header::Absent; 2]));
    assert!(!is_list([Header::In(2); 2]) && !is_list([Header::First, Header::In(2)]));
}

fn without(columns: &[&str]) -> CompareSpec {
    CompareSpec {
        ignored_columns: columns.iter().map(ToString::to_string).collect(),
        ..CompareSpec::default()
    }
}

#[test]
fn a_column_left_out_is_no_difference() {
    let files = pair(
        "Id,Name,Changed,Old\n1,Tea,mon,x\n2,Milk,mon,x\n3,Salt,tue,x\n",
        "Id,Name,Changed\n1,Tea,wed\n2,Milk,thu\n3,Salt,fri\n",
    );
    let differs = |columns: &[&str]| finish(&files, &without(columns)).map(|o| o.differs());
    assert_eq!(differs(&[]), Ok(true));
    assert_eq!(differs(&["Changed"]), Ok(true));
    assert_eq!(differs(&["Changed", "Old"]), Ok(false));
    // The program would choose this column as the key.
    let outcome = finish(&files, &without(&["Id"])).expect("a result");
    assert_eq!(outcome.plan.key[0].first, 1);
    assert_eq!(outcome.plan.ignored, [vec![0], vec![0]]);
    let all = differs(&["Id", "Name", "Changed"]);
    assert_eq!(all, Err(vec![PlanProblem::NothingLeft]));
}

/// Two files with one column would be lists, and a list has no column to leave out.
#[test]
fn leaving_out_the_only_column_leaves_nothing() {
    let files = both([b"a\n1\n", b"a\n2\n"], &InputSpec::default());
    let problems = finish(&files, &without(&["a"])).map(|outcome| outcome.differs());
    assert_eq!(problems, Err(vec![PlanProblem::NothingLeft]));
}

proptest! {
    /// Whatever stands above the header, also a quotation mark that is never closed.
    #[test]
    fn lines_above_the_header_change_nothing_below(
        above in proptest::collection::vec("[a;,\"\u{105} ]{0,6}", 0..5),
        end in prop_oneof![Just("\n"), Just("\r\n"), Just("\r")],
        rows in proptest::collection::vec("[ab]{0,2},[ab\"]{0,1}[0-9]", 1..6),
        size in 1..40usize,
    ) {
        let table = ["Id,Name".to_owned()].into_iter().chain(rows).collect::<Vec<_>>().join(end);
        let line = u32::try_from(above.len()).expect("a few") + 1;
        let text: String = above.iter().flat_map(|line| [line, end]).collect::<String>() + &table;
        let spec = InputSpec { separator: Some(b','), ..InputSpec::default() };
        let alone = read_bytes(table.as_bytes(), &spec, size).map(|file| shown(&file));
        let spec = InputSpec { header: Header::In(line), ..spec };
        let below = read_bytes(text.as_bytes(), &spec, size).map(|file| shown(&file));
        let moved = |line: u32, by: u32| line + by - 1;
        match (alone, below) {
            (Ok((names, mut rows)), below) => {
                rows.iter_mut().for_each(|row| row.0 = moved(row.0, line));
                prop_assert_eq!(below, Ok((names, rows)));
            }
            (Err(ReadProblem::UnclosedQuote { line: opened }), below) => {
                let problem = ReadProblem::UnclosedQuote { line: moved(opened, line) };
                prop_assert_eq!(below, Err(problem));
            }
            (Err(problem), _) => prop_assert!(false, "{:?}", problem),
        }
    }
}
