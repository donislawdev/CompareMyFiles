//! The engine asked the way the window will ask it: bytes in, steps, and a result.

use std::collections::BTreeMap;

use compare_engine::{
    CompareSpec, Comparison, Encoding, File, InputSpec, Kind, Ledger, Note, Outcome, PlanProblem,
    Progress, Read, ReadProblem, Reading, Side, Step,
};
use proptest::prelude::*;

/// Reads bytes cut into pieces of this size.
fn read_bytes(bytes: &[u8], spec: InputSpec, size: usize) -> Result<File, ReadProblem> {
    let mut reading = Reading::new(spec);
    loop {
        for piece in bytes.chunks(size) {
            if reading.take(piece)? == Step::Done {
                break;
            }
        }
        match reading.end()? {
            Read::Again(next) => reading = next,
            Read::Done(file) => return Ok(file),
        }
    }
}

/// How a person would see the file: names, rows and what was unusual.
fn shown(file: &File) -> (Vec<String>, Vec<Vec<String>>) {
    let table = &file.table;
    let columns = 0..table.names().len();
    let row = |r| {
        columns
            .clone()
            .map(|c| table.cell(c, r).to_owned())
            .collect()
    };
    (table.names().to_vec(), (0..table.rows()).map(row).collect())
}

fn read(text: &str) -> File {
    let spec = InputSpec {
        encoding: None,
        separator: Some(b','),
    };
    read_bytes(text.as_bytes(), spec, 1 << 20).expect("a table")
}

fn compare(comparison: &Comparison, key: &[&str]) -> Outcome {
    // Every setting is named here, so a new one does not compile until it is tested.
    let spec = CompareSpec {
        key: key.iter().map(ToString::to_string).collect(),
    };
    let mut work = comparison.start(comparison.plan(&spec).expect("fits"));
    loop {
        match comparison.step(work).expect("the sums agree") {
            Progress::More(next) => work = next,
            Progress::Done(outcome) => return outcome,
        }
    }
}

fn pair(first: &str, second: &str) -> Comparison {
    Comparison {
        first: read(first),
        second: read(second),
        identical: false,
    }
}

#[test]
fn other_settings_do_not_need_the_files_again() {
    let files = pair("a,b\n1,2\n3,4\n", "a,b\n1,4\n3,2\n");
    let by = |key: &[&str]| {
        let Ledger {
            same,
            changed,
            files,
        } = compare(&files, key).ledger;
        (same, changed, files.map(|file| file.alone))
    };
    assert_eq!(by(&["a"]), (0, 2, [0, 0]));
    assert_eq!(by(&["b"]), (0, 2, [0, 0]));
    assert_eq!(by(&["a", "b"]), (0, 0, [2, 2]));
    let spec = CompareSpec { key: Vec::new() };
    assert_eq!(files.plan(&spec), Err(vec![PlanProblem::NoKey]));
}

#[test]
fn a_file_of_many_pieces_is_read_whole() {
    let rows = 300_000;
    let line = |i: usize| format!("{i},some text that makes the row longer\n");
    let head = || std::iter::once("Id,V\n".to_owned());
    let text: String = head().chain((0..rows).map(line)).collect();
    let backwards: String = head().chain((0..rows).rev().map(line)).collect();
    let outcome = compare(&pair(&text, &backwards), &["Id"]);
    let Ledger { same, changed, .. } = outcome.ledger;
    assert_eq!((same, changed), (rows as u64, 0));
    assert_eq!(outcome.matches.partner(0), Some(rows - 1));
}

/// The bytes of a text saved in an encoding.
fn saved(text: &str, encoding: &str) -> Vec<u8> {
    match encoding {
        "utf-8" => text.as_bytes().to_vec(),
        "utf-16le" => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        "utf-16be" => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        // Windows-1250, only the Polish letters used here, by the table of the standard.
        _ => text
            .chars()
            .map(|c| match c {
                '\u{105}' => 0xB9,
                '\u{142}' => 0xB3,
                '\u{17C}' => 0xBF,
                '\u{F3}' => 0xF3,
                '\u{107}' => 0xE6,
                '\u{119}' => 0xEA,
                '\u{144}' => 0xF1,
                '\u{15B}' => 0x9C,
                other => u8::try_from(other).expect("ASCII"),
            })
            .collect(),
    }
}

#[test]
fn a_person_can_say_how_a_file_is_saved() {
    let spec = InputSpec {
        encoding: Encoding::named("latin2"),
        separator: Some(b':'),
    };
    let file = read_bytes(b"a:b\n\xB1,\xA1:2\n", spec, 3).expect("a table");
    assert_eq!(file.table.cell(0, 0), "\u{105},\u{104}");
    assert_eq!(file.layout.encoding.name(), "ISO-8859-2");
}

#[test]
fn a_file_is_recognised_however_it_was_saved() {
    // One word in every row could be a word of another language in another encoding.
    let words = [
        "\u{142}\u{F3}d\u{17C}",
        "m\u{105}ka",
        "\u{15B}ruba",
        "cz\u{119}\u{15B}\u{107}",
        "Gda\u{144}sk",
        "ma\u{142}y st\u{F3}\u{142}",
    ];
    let row = |i: usize| format!("{i};{} {i};{i},50\r\n", words[i % words.len()]);
    let rows: String = (1..60).map(row).collect();
    let text = format!("Id;Name;Price\r\n{rows}");
    let expected = shown(&read_bytes(text.as_bytes(), InputSpec::default(), 999).expect("a table"));
    assert_eq!((expected.0.len(), expected.1.len()), (3, 59));
    for (encoding, name) in [
        ("utf-8", "UTF-8"),
        ("utf-16le", "UTF-16LE"),
        ("utf-16be", "UTF-16BE"),
        ("windows-1250", "windows-1250"),
    ] {
        for size in [1, 7, 4096] {
            let bytes = saved(&text, encoding);
            let file = read_bytes(&bytes, InputSpec::default(), size).expect("a table");
            assert_eq!(file.layout.encoding.name(), name);
            assert_eq!(file.layout.separator, Some(b';'));
            assert_eq!(shown(&file), expected, "{encoding} in pieces of {size}");
            assert_eq!(file.notes, []);
        }
    }
}

#[test]
fn a_few_damaged_letters_do_not_change_the_encoding() {
    let mut bytes = saved(&"\u{105},b\n".repeat(40), "utf-8");
    bytes.extend_from_slice(b"\xB3,x\ny,z\xC5");
    let file = read_bytes(&bytes, InputSpec::default(), 10).expect("a table");
    assert!(file.layout.encoding.is_utf_8());
    let Some(Note::UnreadableCharacters(lines)) = file.notes.first() else {
        panic!("{:?}", file.notes);
    };
    assert_eq!((lines.count, &lines.first[..]), (2, &[41, 42][..]));
    assert_eq!(file.table.cell(0, 39), "\u{FFFD}");
}

#[test]
fn what_is_not_a_table_in_a_text_is_refused() {
    for (bytes, kind) in [
        (&b"PK\x03\x04rest"[..], Kind::Packed),
        (b"%PDF-1.7", Kind::Pdf),
        (b"\r\n <HTML><table>", Kind::Markup),
        (b"\x89PNG\r\n\x1A\n\0\0\0\x0DIHDR", Kind::NotText),
        (&[0; 5000], Kind::NotText),
    ] {
        for size in [1, 5000] {
            let answer = read_bytes(bytes, InputSpec::default(), size).err();
            assert_eq!(answer, Some(ReadProblem::Unsupported(kind)));
        }
    }
}

type Row = (String, String);
/// How many rows have a value, in the first and in the second file.
type Counts<'a> = BTreeMap<&'a str, [u64; 2]>;

/// The sums, counted in the plainest way: for each key, as many identical rows as both files
/// have, and as many pairs as the file with fewer such rows allows.
fn expected(first: &[Row], second: &[Row]) -> (u64, u64) {
    let mut keys: BTreeMap<&str, Counts> = BTreeMap::new();
    for (side, rows) in [first, second].into_iter().enumerate() {
        for (key, value) in rows.iter().filter(|(key, _)| !key.is_empty()) {
            keys.entry(key).or_default().entry(value).or_default()[side] += 1;
        }
    }
    let smaller = |[a, b]: [u64; 2]| a.min(b);
    let same: u64 = keys
        .values()
        .flat_map(BTreeMap::values)
        .copied()
        .map(smaller)
        .sum();
    let rows_of = |values: &Counts| {
        values
            .values()
            .fold([0, 0], |[a, b], [c, d]| [a + c, b + d])
    };
    (
        same,
        keys.values().map(rows_of).map(smaller).sum::<u64>() - same,
    )
}

fn some_rows() -> impl Strategy<Value = Vec<Row>> {
    proptest::collection::vec(("[abc]{0,1}", "[xyz]"), 0..12)
}

proptest! {
    #[test]
    fn the_sums_are_those_of_a_plain_count(first in some_rows(), second in some_rows()) {
        let text = |rows: &[Row]| {
            rows.iter().fold("k,v\n".to_owned(), |text, (k, v)| text + k + "," + v + "\n")
        };
        let files = pair(&text(&first), &text(&second));
        let Ledger { same, changed, files: counts } = compare(&files, &["k"]).ledger;
        prop_assert_eq!((same, changed), expected(&first, &second));
        prop_assert_eq!(counts.map(|c| c.rows), [first.len() as u64, second.len() as u64]);

        let Comparison { first, second, .. } = files;
        let swapped = Comparison { first: second, second: first, identical: false };
        let outcome = compare(&swapped, &["k"]);
        prop_assert_eq!((outcome.ledger.same, outcome.ledger.changed), (same, changed));
        prop_assert_eq!(outcome.matches.alone(Side::First).len() as u64, counts[1].alone);
    }

    /// A writer that puts a value in quotation marks when it has to. The reader finds the same
    /// table, or says that it cannot tell what the separator is.
    #[test]
    fn what_was_written_is_read(
        rows in proptest::collection::vec(proptest::collection::vec("[a1,;|\t\"\n\r \u{105}]{0,4}", 3), 1..8),
        sign in prop_oneof![Just(','), Just(';'), Just('\t'), Just('|')],
        end in prop_oneof![Just("\n"), Just("\r\n"), Just("\r")],
        encoding in prop_oneof![Just("utf-8"), Just("utf-16le"), Just("utf-16be"), Just("mark")],
        size in 1..50usize,
    ) {
        let cell = |value: &String| {
            let needs_marks = value.contains([sign, '"', '\n', '\r']);
            if needs_marks { format!("\"{}\"", value.replace('"', "\"\"")) } else { value.clone() }
        };
        let line = |row: &Vec<String>| row.iter().map(cell).collect::<Vec<_>>().join(&sign.to_string()) + end;
        let mut text = ["h1", "h2", "h3"].join(&sign.to_string()) + end;
        rows.iter().for_each(|row| text += &line(row));
        let bytes = match encoding {
            "mark" => saved(&format!("\u{FEFF}{text}"), "utf-16le"),
            // Without a mark at the start enough signs from ASCII have to show what it is.
            other => saved(&text, other),
        };
        match read_bytes(&bytes, InputSpec::default(), size) {
            Ok(file) => {
                let written: Vec<_> = rows.iter().filter(|row| row.iter().any(|v| !v.is_empty())).cloned().collect();
                prop_assert_eq!(shown(&file).1, written);
            }
            Err(problem) => prop_assert!(matches!(problem, ReadProblem::UnclearSeparator { .. }), "{:?}", problem),
        }
    }

    #[test]
    fn any_bytes_are_answered_the_same_in_any_pieces(
        bytes in proptest::collection::vec(prop_oneof![any::<u8>(), Just(b','), Just(b'"'), Just(b'\n'), Just(b'\r')], 0..200),
        size in 1..99usize,
        given in prop_oneof![Just(None), Just(Some("windows-1250")), Just(Some("utf-8")), Just(Some("utf-16be")), Just(Some("shift_jis"))],
    ) {
        let spec = InputSpec { encoding: given.and_then(Encoding::named), separator: None };
        let answer = |size| read_bytes(&bytes, spec, size).map(|file| (shown(&file), file.notes));
        prop_assert_eq!(answer(size), answer(usize::MAX));
    }
}
