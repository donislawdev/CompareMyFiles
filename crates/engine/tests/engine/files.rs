//! Files as other programs save them, and files that are damaged. Every one in the folder is
//! here with what has to come out of it.

use std::fs;
use std::path::PathBuf;

use compare_engine::{CompareSpec, File, InputSpec, Kind, Lines, Note, PlanProblem, ReadProblem};

use crate::support;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/files/csv")
}

fn read(name: &str) -> Result<File, ReadProblem> {
    let bytes = fs::read(folder().join(name)).expect("the file is there");
    support::read_bytes(&bytes, &InputSpec::default(), 1 << 20)
}

fn values(file: &File) -> Vec<Vec<String>> {
    let table = &file.table;
    let columns = 0..table.names().len();
    let row = |row| {
        columns
            .clone()
            .map(|c| table.text(c, row).replace('\r', ""))
            .collect()
    };
    std::iter::once(table.names().to_vec())
        .chain((0..table.rows()).map(row))
        .collect()
}

/// The file, its encoding, its separator and whether the encoding was guessed.
type Saved = (&'static str, &'static str, char, bool);
/// One table, saved in these ways.
const SAVED: [Saved; 13] = [
    ("plain.csv", "UTF-8", ',', false),
    ("excel-utf-8.csv", "UTF-8", ';', false),
    ("excel-polish.csv", "windows-1250", ';', true),
    ("excel-unicode-text.txt", "UTF-16LE", '\t', false),
    ("utf-16-be.csv", "UTF-16BE", ',', false),
    ("utf-16-no-mark.csv", "UTF-16LE", ';', false),
    ("iso-8859-2.csv", "ISO-8859-2", ';', true),
    ("tabs.tsv", "UTF-8", '\t', false),
    ("pipes.csv", "UTF-8", '|', false),
    ("sep-line.csv", "windows-1250", ';', true),
    ("old-mac.csv", "UTF-8", ',', false),
    ("all-quoted.csv", "UTF-8", ',', false),
    ("no-last-line-end.csv", "UTF-8", ',', false),
];

#[test]
fn one_table_is_the_same_however_it_was_saved() {
    let plain = values(&read("plain.csv").expect("a table"));
    assert_eq!((plain.len(), plain[0].len()), (13, 4));
    for (name, encoding, separator, guessed) in SAVED {
        let file = read(name).expect(name);
        let form = support::text_form(&file);
        assert_eq!(form.encoding.name(), encoding, "{name}");
        assert_eq!(form.separator.map(char::from), Some(separator), "{name}");
        assert_eq!(form.guessed, guessed, "{name}");
        assert_eq!(values(&file), plain, "{name}");
        assert_eq!(file.notes, [], "{name}");
    }
}

fn lines(first: &[u32]) -> Lines {
    let mut lines = Lines::default();
    first.iter().for_each(|&line| lines.add(line));
    lines
}

/// A file that is read, with the last value of its first column and the notes.
type Odd = (&'static str, &'static str, Vec<Note>);

fn odd() -> [Odd; 9] {
    let unreadable = |line| vec![Note::UnreadableCharacters(lines(&[line]))];
    let empty = |line| Note::EmptyRows(lines(&[line]));
    [
        (
            "title-above.csv",
            "2;Milk;6",
            // With commas in the title and in the prices the comma seems to split the file.
            vec![
                Note::TitleAbove { line: 4 },
                empty(3),
                Note::UnevenRows {
                    shorter: 2,
                    longer: 0,
                    lines: lines(&[2, 4]),
                },
            ],
        ),
        (
            "title-from-excel.csv",
            "2",
            vec![
                Note::TitleAbove { line: 3 },
                empty(2),
                Note::NamelessColumns {
                    count: 2,
                    first: "B".into(),
                },
            ],
        ),
        (
            "no-header.csv",
            "3",
            vec![Note::DataInHeader {
                value: "5.50".into(),
            }],
        ),
        ("one-column.csv", "Nowak", vec![]),
        (
            "lost-quote.csv",
            "2",
            vec![Note::TextAfterQuote(lines(&[2]))],
        ),
        ("cut-letter.csv", "3", unreadable(4)),
        ("two-encodings.csv", "4", unreadable(4)),
        ("cut-utf-16.csv", "2", unreadable(3)),
        (
            "uneven-rows.csv",
            "3",
            vec![
                Note::EmptyRows(lines(&[4])),
                Note::UnevenRows {
                    shorter: 1,
                    longer: 1,
                    lines: lines(&[2, 3]),
                },
                Note::NamelessColumns {
                    count: 1,
                    first: "D".into(),
                },
            ],
        ),
    ]
}

/// A file that cannot be read, and why.
const REFUSED: [(&str, ReadProblem); 8] = [
    ("empty.csv", ReadProblem::Empty),
    ("only-mark.csv", ReadProblem::Empty),
    ("only-blank-lines.csv", ReadProblem::Empty),
    (
        "unclear-separator.csv",
        ReadProblem::UnclearSeparator {
            first: b',',
            second: b';',
        },
    ),
    ("unclosed-quote.csv", ReadProblem::UnclosedQuote { line: 3 }),
    ("zeros.csv", ReadProblem::Unsupported(Kind::NotText)),
    ("web-page.xls", ReadProblem::Unsupported(Kind::Markup)),
    ("xml-table.xls", ReadProblem::Unsupported(Kind::Markup)),
];

#[test]
fn odd_files_are_read_with_notes_or_refused_with_a_reason() {
    for (name, last, notes) in odd() {
        let file = read(name).expect(name);
        let rows = file.table.rows();
        assert_eq!(file.table.text(0, rows - 1), last, "{name}");
        assert_eq!(file.notes, notes, "{name}");
    }
    for (name, problem) in REFUSED {
        assert_eq!(read(name).err(), Some(problem), "{name}");
    }
}

#[test]
fn every_file_of_the_folder_is_tested() {
    let mut there: Vec<String> = fs::read_dir(folder())
        .expect("the folder")
        .map(|entry| entry.expect("a file").file_name())
        .map(|name| name.into_string().expect("a plain name"))
        .collect();
    there.sort_unstable();
    let mut tested: Vec<&str> = SAVED.iter().map(|(name, ..)| *name).collect();
    tested.extend(odd().iter().map(|(name, ..)| *name));
    tested.extend(REFUSED.iter().map(|(name, _)| *name));
    tested.sort_unstable();
    assert_eq!(there, tested);
}

/// Nobody says what the key is, so the program has to find one or ask, also when two files have
/// nothing to do with each other.
#[test]
fn any_two_files_get_a_plan_or_a_question() {
    let is_table = |bytes: &Vec<u8>| support::read_bytes(bytes, &InputSpec::default(), 999).is_ok();
    let files: Vec<Vec<u8>> = fs::read_dir(folder())
        .expect("the folder")
        .map(|entry| fs::read(entry.expect("an entry").path()).expect("a file"))
        .filter(is_table)
        .collect();
    let (mut plans, mut questions) = (0, 0);
    for first in &files {
        for second in &files {
            let comparison = support::both([first, second], &InputSpec::default());
            match support::finish(&comparison, &CompareSpec::default()) {
                Ok(_) => plans += 1,
                Err(problems) => {
                    let asked = matches!(problems[..], [PlanProblem::NoKey { .. }]);
                    assert!(asked, "{problems:?}");
                    questions += 1;
                }
            }
        }
    }
    // The same table saved in other ways is a plan, and strangers are a question.
    assert!(
        plans > 100 && questions > 20,
        "{plans} plans, {questions} questions"
    );
}
