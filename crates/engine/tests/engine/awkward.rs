//! Workbooks that other programs write in unusual ways, and those that are damaged or hostile. Every
//! one in the folders is here with what has to come out of it.

use std::fs;
use std::path::PathBuf;

use compare_engine::{File, Form, InputSpec, Kind, ReadProblem};

use crate::sheets::{cells, unusual, without_header};
use crate::support::read_bytes;

fn folder(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/files")
        .join(name)
}

fn open(folder_name: &str, name: &str, spec: &InputSpec) -> Result<File, ReadProblem> {
    let bytes = fs::read(folder(folder_name).join(name)).expect("the file is there");
    read_bytes(&bytes, spec, 1 << 20)
}

/// A file, its cells and what is said about it.
type Awkward = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const AWKWARD: [Awkward; 29] = [
    ("absolute-path", &["A1 Number 1"], &[]),
    (
        "bad-text-index",
        &["A1 Number 1", "B1 Error \u{FFFD}"],
        &["unreadable B1"],
    ),
    ("bad-zip-time", &["A1 Number 1"], &[]),
    (
        "bool-error",
        &[
            "A1 Logical TRUE",
            "B1 Logical FALSE",
            "C1 Error #DIV/0!",
            "D1 Error #N/A",
            "E1 Error #SPILL!",
            "F1 Number 1",
        ],
        &[],
    ),
    (
        "cdata-number",
        &["A1 Number 42", "B1 Number 42", "C1 Number 42"],
        &[],
    ),
    (
        "cdata-text",
        &["A1 Text a<b", "B1 Text xyz", "C1 Text a<b"],
        &[],
    ),
    ("comment-in-value", &["A1 Number 42", "B1 Text ab"], &[]),
    ("date-1904", &["A1 Date 2026-05-01"], &[]),
    (
        "date-formats",
        &[
            "A1 Date 2026-05-01",
            "B1 Date 36:00",
            "C1 Number 5",
            "D1 Number 7",
            "E1 Date 2026-05-01 12:00",
            "F1 Date 2026-05-01",
            "G1 Number 3.5",
            "H1 Number 46143",
            "I1 Date 2026-05-01",
        ],
        &[],
    ),
    (
        "date-iso",
        &["A1 Date 2026-05-01", "B1 Date 2026-05-01"],
        &[],
    ),
    ("duplicate-cell", &["A1 Number 2"], &["repeated A1"]),
    ("empty-text", &["D1 Number 1"], &[]),
    ("entity-in-number", &["A1 Number 42", "B1 Number 42"], &[]),
    (
        "escaped-twice",
        &[
            "A1 Text &lt;b&gt; &amp;",
            "B1 Text &lt;b&gt;",
            "C1 Text &amp;",
        ],
        &[],
    ),
    ("far-corner", &["A1 Number 1", "XFD1048576 Number 2"], &[]),
    (
        "formulas",
        &[
            "A1 Number 2",
            "B1 Formula =1+2",
            "C1 Text ab",
            "D1 Number 4",
            "A2 Number 5",
            "D2 Number 10",
        ],
        &["no result B1"],
    ),
    (
        "hidden",
        &["A1 Number 1", "B1 Number 2", "A2 Number 3"],
        &[
            "other sheets Sheet2 Sheet3",
            "hidden rows [2]",
            "hidden columns B",
        ],
    ),
    (
        "merged",
        &["A1 Text wide", "A2 Number 1"],
        &["merged A1:B1"],
    ),
    (
        "mixed-positions",
        &["C3 Number 1", "D3 Number 2", "A4 Number 3"],
        &[],
    ),
    (
        "no-positions",
        &["A1 Number 1", "B1 Number 2", "A2 Number 3"],
        &[],
    ),
    (
        "numbers",
        &[
            "A1 Number 12345678901234567890",
            "B1 Number 0.3",
            "C1 Number 1E+300",
            "D1 Number 0",
            "E1 Number 1E-320",
            "F1 Number 123456789012345678",
            "G1 Number 7",
            "H1 Number 0.1",
        ],
        &[],
    ),
    (
        "out-of-order",
        &["A2 Number 3", "A5 Number 2", "B5 Number 1"],
        &[],
    ),
    ("prefixed-xml", &["A1 Number 1", "B1 Text two"], &[]),
    ("strict-ooxml", &["A1 Number 1"], &[]),
    (
        "text-kinds",
        &[
            "A1 Text   spaces  ",
            "B1 Text bold plain",
            "C1 Text kanji",
            "D1 Text line1\nline2",
            "E1 Text a\rb & <c>",
            "F1 Text a\u{A0}b",
            "G1 Text 00123",
            "H1 Text from formula",
        ],
        &[],
    ),
    (
        "utf16-xml",
        &["A1 Number 1", "B1 Text \u{17C}\u{F3}\u{142}w"],
        &[],
    ),
    (
        "utf8-bom",
        &["A1 Number 1", "B1 Text \u{17C}\u{F3}\u{142}w"],
        &[],
    ),
    (
        "wrong-dimension",
        &["A1 Number 1", "C1 Number 2", "B9 Number 3"],
        &[],
    ),
    ("zero-zip-time", &["A1 Number 1"], &[]),
];

#[test]
fn an_awkward_workbook_is_read_as_it_is() {
    for (name, expected, notes) in AWKWARD {
        let file = open("xlsx", &format!("{name}.xlsx"), &without_header()).expect(name);
        assert_eq!(cells(&file.table), expected, "{name}");
        assert_eq!(unusual(&file), notes, "{name}");
    }
}

#[test]
fn every_awkward_workbook_is_tested() {
    let mut there: Vec<String> = fs::read_dir(folder("xlsx"))
        .expect("the folder")
        .map(|entry| entry.expect("an entry").path())
        .map(|path| {
            path.file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    there.sort_unstable();
    assert_eq!(there, AWKWARD.map(|(name, ..)| name));
}

/// Written by openpyxl, which leaves the results of the formulas out.
#[test]
fn a_workbook_of_another_library_is_read() {
    let file = open("other", "plain.xlsx", &without_header()).expect("a table");
    let expected = [
        "A1 Text \u{17C}\u{F3}\u{142}w",
        "B1 Text   spaces  ",
        "C1 Text 00123",
        "D1 Number 1234.5",
        "E1 Number 0.1",
        "F1 Logical TRUE",
        "G1 Logical FALSE",
        "H1 Text a\u{A0}b",
        "I1 Text line1\nline2",
        "J1 Number 123456789012345",
        "A2 Date 2026-05-01",
        "B2 Date 2026-05-01 12:00",
        "C2 Date 36:00",
        "D2 Formula =1+1",
        "E2 Formula =1/0",
        "F2 Formula =\"x\"&\"y\"",
        "A5 Text after a gap",
        "A7 Text wide",
        "C9 Number -7",
    ];
    assert_eq!(cells(&file.table), expected);
    let notes = [
        "other sheets Hidden one",
        "hidden rows [9]",
        "merged A7:C7",
        "no result D2 E2 F2",
    ];
    assert_eq!(unusual(&file), notes);
    assert!(matches!(&file.layout.form, Form::Sheet { name } if name == "Dane"));
}

/// Files that would freeze a careless program or take all of the memory.
#[test]
fn a_hostile_workbook_ends_soon() {
    let sheet = || Some("xl/worksheets/sheet1.xml".to_owned());
    for (name, problem) in [
        ("deep-xml.xlsx", ReadProblem::Damaged { part: sheet() }),
        ("entity-bomb.xlsx", ReadProblem::Damaged { part: sheet() }),
        ("many-cells.xlsx", ReadProblem::Damaged { part: sheet() }),
        ("one-huge-text.xlsx", ReadProblem::Damaged { part: sheet() }),
        ("row-overflow.xlsx", ReadProblem::Damaged { part: sheet() }),
        (
            "hostile-ods-repeat.ods",
            ReadProblem::Unsupported(Kind::OpenSpreadsheet),
        ),
    ] {
        let answer = open("hostile", name, &without_header()).err();
        assert_eq!(answer, Some(problem), "{name}");
    }
    let file = open("hostile", "huge-count.xlsx", &without_header()).expect("a table");
    assert_eq!(cells(&file.table), ["A1 Text x"]);
    let file = open("hostile", "string-index.xlsx", &without_header()).expect("a table");
    assert_eq!(cells(&file.table), ["A1 Error \u{FFFD}"]);
    assert_eq!(unusual(&file), ["unreadable A1"]);
    let there = fs::read_dir(folder("hostile")).expect("the folder").count();
    assert_eq!(there, 8);
}
