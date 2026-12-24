//! Which sheet of a workbook is compared, and what is said about its cells.

use compare_engine::{File, Form, Header, InputSpec, Note, ReadProblem, Table};

use crate::support::read_bytes;
use crate::workbook::{Sheet, one_sheet, workbook};

pub fn without_header() -> InputSpec {
    InputSpec {
        header: Header::Absent,
        ..InputSpec::default()
    }
}

/// Every cell with a value: `A1 Number 42`. The names of the columns are its letters.
pub fn cells(table: &Table) -> Vec<String> {
    let mut all = Vec::new();
    for row in 0..table.rows() {
        for (column, letters) in table.names().iter().enumerate() {
            let cell = table.cell(column, row);
            if !cell.text.is_empty() {
                all.push(format!(
                    "{letters}{} {:?} {}",
                    table.line(row),
                    cell.kind,
                    cell.text
                ));
            }
        }
    }
    all
}

/// The notes with the places they name, and without those about rows and columns that are empty.
pub fn unusual(file: &File) -> Vec<String> {
    let notes = file.notes.iter().filter_map(|note| {
        Some(match note {
            Note::EmptyRows(_) | Note::EmptyColumns { .. } => return None,
            Note::HiddenRows(rows) => format!("hidden rows {:?}", rows.first),
            Note::HiddenColumns(places) => format!("hidden columns {}", places.first.join(" ")),
            Note::MergedCells(places) => format!("merged {}", places.first.join(" ")),
            Note::NoResult(places) => format!("no result {}", places.first.join(" ")),
            Note::UnreadableCells(places) => format!("unreadable {}", places.first.join(" ")),
            Note::UnknownFormats(places) => format!("no format {}", places.first.join(" ")),
            Note::RepeatedCells(places) => format!("repeated {}", places.first.join(" ")),
            Note::OtherSheets(names) => format!("other sheets {}", names.join(" ")),
            other => format!("{other:?}"),
        })
    });
    notes.collect()
}

fn named(sheet: &str) -> InputSpec {
    InputSpec {
        sheet: Some(sheet.to_owned()),
        ..without_header()
    }
}

fn sheet<'a>(name: &'a str, state: &'a str, rows: &'a str) -> Sheet<'a> {
    Sheet { name, state, rows }
}

/// The name of the taken sheet and what is said about it.
type Taken = Result<(&'static str, Vec<String>), ReadProblem>;
type Choice<'a> = (Vec<Sheet<'a>>, InputSpec, Taken);

#[test]
fn the_only_sheet_with_values_is_taken_and_otherwise_a_person_says_it() {
    let one = "<sheetData><row><c><v>1</v></c></row></sheetData>";
    let two = "<sheetData><row><c><v>2</v></c></row></sheetData>";
    // Colours and widths make no value.
    let none = r#"<cols><col min="1" max="3" hidden="1"/></cols><sheetData><row r="1"><c r="A1" s="1"/><c r="B1"><v></v></c></row></sheetData>"#;
    let names = |all: &[&str]| all.iter().map(|&name| name.to_owned()).collect::<Vec<_>>();
    let unclear = |all: &[&str]| Err(ReadProblem::UnclearSheet { sheets: names(all) });
    let (shown, hidden) = ("visible", "hidden");
    let cases: [Choice; 9] = [
        (
            vec![sheet("A", shown, none), sheet("B", shown, one)],
            without_header(),
            Ok(("B", vec![])),
        ),
        (
            vec![sheet("A", shown, one), sheet("B", hidden, two)],
            without_header(),
            Ok(("A", vec!["other sheets B".to_owned()])),
        ),
        (
            vec![sheet("A", shown, none), sheet("B", "veryHidden", two)],
            without_header(),
            Ok(("B", vec!["HiddenSheet".to_owned()])),
        ),
        (
            vec![sheet("A", shown, one), sheet("B", shown, two)],
            without_header(),
            unclear(&["A", "B"]),
        ),
        (
            vec![
                sheet("A", shown, none),
                sheet("B", hidden, one),
                sheet("C", hidden, two),
            ],
            without_header(),
            unclear(&["B", "C"]),
        ),
        (
            vec![sheet("A", shown, none)],
            without_header(),
            Err(ReadProblem::Empty),
        ),
        (
            vec![sheet("Sales May", shown, one), sheet("B", hidden, two)],
            named("B"),
            Ok(("B", vec![])),
        ),
        (
            vec![sheet("Sales May", shown, one), sheet("B", shown, two)],
            named(" sales may "),
            Ok(("Sales May", vec![])),
        ),
        (
            vec![sheet("A", shown, one)],
            named("B"),
            Err(ReadProblem::NoSuchSheet {
                name: "B".to_owned(),
                sheets: names(&["A"]),
            }),
        ),
    ];
    for (number, (sheets, spec, expected)) in cases.into_iter().enumerate() {
        let answer = read_bytes(&workbook(&sheets, &[]), &spec, 1 << 20).map(|file| {
            let Form::Sheet { name } = &file.layout.form else {
                panic!("a text");
            };
            (name.clone(), unusual(&file))
        });
        let expected = expected.map(|(name, notes)| (name.to_owned(), notes));
        assert_eq!(answer, expected, "case {number}");
    }
}

#[test]
fn what_stands_above_the_header_is_not_data() {
    let rows = r#"<sheetData><row r="1" hidden="1"><c r="A1"><v>x</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Id</t></is></c></row><row r="5"><c r="A5"><v>7</v></c></row></sheetData><mergeCells><mergeCell ref="A1:B2"/><mergeCell ref="A1:A3"/></mergeCells>"#;
    let read = |header| {
        let spec = InputSpec {
            header,
            ..InputSpec::default()
        };
        read_bytes(&one_sheet(rows), &spec, 1 << 20)
    };
    let file = read(Header::In(3)).expect("a table");
    assert_eq!(file.table.names(), ["Id"]);
    assert_eq!(cells(&file.table), ["Id5 Number 7"]);
    assert_eq!(unusual(&file), ["merged A1:A3"]);
    let next = Some(3);
    let problem = ReadProblem::NoHeader { line: 2, next };
    assert_eq!(read(Header::In(2)).err(), Some(problem));
    let problem = ReadProblem::NoHeader {
        line: 9,
        next: None,
    };
    assert_eq!(read(Header::In(9)).err(), Some(problem));
}

#[test]
fn a_list_in_a_sheet_can_stand_in_any_column_but_only_in_one() {
    let read = |rows: &str| {
        let spec = InputSpec {
            is_list: true,
            ..InputSpec::default()
        };
        read_bytes(&one_sheet(rows), &spec, 1 << 20)
    };
    let list = read(
        r#"<sheetData><row r="2"><c r="C2"><v>5</v></c></row><row r="4"><c r="C4"><v>6</v></c></row></sheetData>"#,
    );
    assert_eq!(
        cells(&list.expect("a list").table),
        ["C2 Number 5", "C4 Number 6"]
    );
    let table = read(r#"<sheetData><row><c><v>5</v></c><c><v>6</v></c></row></sheetData>"#);
    assert_eq!(table.err(), Some(ReadProblem::NotAList { columns: 2 }));
    assert_eq!(read("<sheetData/>").expect("an empty list").table.rows(), 0);
}

#[test]
fn what_a_cell_cannot_say_is_told() {
    let rows = concat!(
        r#"<sheetData><row r="1"><c r="A1" s="9"><v>5</v></c><c r="B1"><v>5 zl</v></c>"#,
        r#"<c r="C1" t="b"><v>2</v></c><c r="D1" t="new"><v>5</v></c><c r="E1" s="1"><v>0</v></c>"#,
        r#"<c r="F1" s="1"><v>-3</v></c><c r="G1" s="2"><v>0</v></c></row>"#,
        r#"<row r="2"><c r="A2"><f t="shared" ref="A2:A3" si="0">B2*2</f></c><c r="B2" t="str"><f>""</f><v></v></c></row>"#,
        r#"<row r="3"><c r="A3"><f t="shared" si="0"/><v/></c></row></sheetData>"#,
    );
    let file = read_bytes(&one_sheet(rows), &without_header(), 1 << 20).expect("a table");
    let expected = [
        "A1 Number 5",
        "B1 Error \u{FFFD}",
        "C1 Error \u{FFFD}",
        "D1 Error \u{FFFD}",
        "E1 Number 0",
        "F1 Number -3",
        "G1 Date 00:00",
        "A2 Formula =B2*2",
        "A3 Formula =[A2]",
    ];
    assert_eq!(cells(&file.table), expected);
    assert_eq!(
        unusual(&file),
        ["no result A2 A3", "unreadable B1 C1 D1", "no format A1"]
    );
}
