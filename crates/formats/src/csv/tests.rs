use super::*;
use crate::Encoding;
use proptest::prelude::*;

/// A plain file, where the first row has the names of the columns.
fn layout(separator: Option<u8>, skipped: u32) -> Layout {
    Layout {
        encoding: Encoding::named("utf-8").expect("known"),
        guessed: false,
        separator,
        header: Header::First,
        is_list: false,
        skipped,
        table_below: None,
    }
}

/// Cuts the text into pieces of this many letters.
fn read(text: &str, amount: usize) -> Result<(Table, Vec<Note>), ReadProblem> {
    let mut reader = CsvReader::new(Some(b','), 0);
    let letters: Vec<char> = text.chars().collect();
    for piece in letters.chunks(amount) {
        reader.take(&piece.iter().collect::<String>())?;
    }
    reader.finish(&layout(Some(b','), 0))
}

fn lines(first: &[u32]) -> Lines {
    let mut lines = Lines::default();
    first.iter().for_each(|&line| lines.add(line));
    lines
}

/// The header and the rows, each with the line it starts in.
fn rows(table: &Table) -> Vec<(u32, Vec<String>)> {
    let columns = 0..table.names().len();
    let row = |r| {
        (
            table.line(r),
            columns
                .clone()
                .map(|c| table.cell(c, r).to_owned())
                .collect(),
        )
    };
    (0..table.rows()).map(row).collect()
}

fn row(line: u32, cells: &[&str]) -> (u32, Vec<String>) {
    (line, cells.iter().map(ToString::to_string).collect())
}

#[test]
fn quotation_marks_and_line_ends() {
    let text = "Id,Note\r\n1,\"a, \"\"b\"\"\r\nc\"\n\n2,\"x\"\"\"\r3,5\" pipe";
    for amount in 1..text.len() {
        let (table, notes) = read(text, amount).expect("correct");
        assert_eq!(table.names(), ["Id", "Note"]);
        assert_eq!(
            rows(&table),
            [
                row(2, &["1", "a, \"b\"\r\nc"]),
                row(5, &["2", "x\""]),
                row(6, &["3", "5\" pipe"])
            ]
        );
        assert_eq!(notes, [Note::EmptyRows(lines(&[4]))]);
    }
}

#[test]
fn a_mark_that_got_lost_is_named() {
    let (table, notes) = read("Id,Size\n1,\"5\" pipe\"\n2,\"6\"\n", 99).expect("correct");
    assert_eq!(table.cell(1, 0), "5 pipe\"");
    assert_eq!(notes, [Note::TextAfterQuote(lines(&[2]))]);
}

#[test]
fn rows_of_another_width_are_read_and_counted() {
    let (table, notes) = read("a,b\n1\n1,2,,\n1,2,3\n,,\n", 99).expect("correct");
    assert_eq!(rows(&table)[0], row(2, &["1", "", ""]));
    assert_eq!(
        notes,
        [
            Note::EmptyRows(lines(&[5])),
            Note::UnevenRows {
                shorter: 1,
                longer: 1,
                lines: lines(&[2, 4])
            },
            Note::NamelessColumns {
                count: 1,
                first: "C".into()
            },
        ]
    );
}

#[test]
fn a_quotation_mark_never_closed_is_named_with_its_line() {
    let problem = read("a,b\n1,\"two\nlines\"\n2,\"open\n3,4\n", 99).err();
    assert_eq!(problem, Some(ReadProblem::UnclosedQuote { line: 4 }));
}

#[test]
fn a_file_without_a_value_is_empty() {
    for text in ["", "\n\r\n", ",,\n\"\"\n"] {
        assert_eq!(read(text, 99).err(), Some(ReadProblem::Empty), "{text:?}");
    }
}

#[test]
fn a_line_that_is_not_data_and_no_separator() {
    for amount in 1..9 {
        let mut reader = CsvReader::new(None, 1);
        let text = "sep=;\r\nName\r\na,b;c\r\n";
        for piece in text.as_bytes().chunks(amount) {
            reader
                .take(std::str::from_utf8(piece).expect("ASCII"))
                .expect("small");
        }
        let (table, notes) = reader.finish(&layout(None, 1)).expect("correct");
        assert_eq!(
            (table.names(), rows(&table)),
            (&["Name".to_owned()][..], vec![row(3, &["a,b;c"])])
        );
        assert_eq!(notes, []);
    }
}

/// What the `csv` crate reads, without the rows that have no value.
fn second_opinion(text: &[u8]) -> Vec<Vec<String>> {
    let mut reader = ::csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text);
    reader
        .records()
        .map(|r| {
            r.expect("text")
                .iter()
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|r| r.iter().any(|cell| !cell.is_empty()))
        .collect()
}

fn without_empty_end(mut cells: Vec<String>) -> Vec<String> {
    while cells.last().is_some_and(String::is_empty) {
        cells.pop();
    }
    cells
}

proptest! {
    #[test]
    fn another_reader_sees_the_same_values(text in "[ab,\"\n\r\u{105}]{0,60}", amount in 1..70usize) {
        // Without the first row, whose values became names of columns.
        let expected = second_opinion(text.as_bytes()).into_iter().skip(1).map(without_empty_end);
        match read(&text, amount) {
            Ok((table, _)) => {
                let ours = rows(&table).into_iter().map(|(_, cells)| without_empty_end(cells));
                prop_assert_eq!(ours.collect::<Vec<_>>(), expected.collect::<Vec<_>>());
            }
            Err(ReadProblem::Empty) => prop_assert_eq!(expected.count(), 0),
            Err(problem) => prop_assert!(
                matches!(problem, ReadProblem::UnclosedQuote { .. }) && text.contains('"'),
                "{problem:?}"
            ),
        }
    }
}
