//! One random table, written as a workbook in many ways and as CSV. Whatever the way, it is the same
//! table, and a damaged file is refused or changes nothing.

use compare_engine::{CompareSpec, Comparison, File, InputSpec, ReadProblem, RowsBy};
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{finish, read_bytes};
use crate::workbook::{Sheet, workbook};

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Nothing,
    Text(String),
    /// Counted in thousandths.
    Number(i64),
    /// A day of January 2026, and whether it is noon.
    Day(u32, bool),
    /// A minute of a day.
    Minute(u32),
    Logical(bool),
}

/// The day before the first one of January 2026, as Excel counts days.
const BEFORE: u32 = 46_022;

impl Value {
    /// What a person who writes CSV by hand puts there.
    fn plain(&self) -> String {
        match self {
            Self::Nothing => String::new(),
            Self::Text(text) => text.clone(),
            Self::Number(number) => {
                let sign = if *number < 0 { "-" } else { "" };
                let (whole, rest) = (number.abs() / 1000, number.abs() % 1000);
                let fraction = format!(".{rest:03}");
                format!(
                    "{sign}{whole}{}",
                    fraction.trim_end_matches('0').trim_end_matches('.')
                )
            }
            Self::Day(day, false) => format!("2026-01-{day:02}"),
            Self::Day(day, true) => format!("2026-01-{day:02} 12:00"),
            Self::Minute(minute) => format!("{:02}:{:02}", minute / 60, minute % 60),
            Self::Logical(value) => value.to_string().to_uppercase(),
        }
    }

    /// The type and the format of the cell, and what is in it.
    fn stored(&self, style: u8, texts: &mut Vec<String>) -> (&'static str, String) {
        match self {
            Self::Nothing => ("", String::new()),
            Self::Text(text) => text_in_xml(text, style, texts),
            Self::Number(number) => (r#" t="n""#, value(&number_in_xml(*number, style))),
            Self::Day(day, is_noon) => {
                let half = if *is_noon { ".5" } else { "" };
                (r#" s="1""#, value(&format!("{}{half}", BEFORE + day)))
            }
            Self::Minute(minute) => (
                r#" s="2""#,
                value(&(f64::from(*minute) / 1440.0).to_string()),
            ),
            Self::Logical(is_true) => (r#" t="b""#, value(&u8::from(*is_true).to_string())),
        }
    }
}

fn value(text: &str) -> String {
    format!("<v>{text}</v>")
}

/// One number the way different programs save it.
fn number_in_xml(number: i64, style: u8) -> String {
    let plain = Value::Number(number).plain();
    let float: f64 = plain.parse().expect("a number");
    match style % 5 {
        0 => plain,
        1 => format!("{float:E}"),
        // All the digits that a program keeps, with the noise after the fifteenth one.
        2 => format!("{float:.16e}"),
        3 => format!(" {float:.6}\n"),
        _ => format!("<![CDATA[{plain}]]><!-- a remark -->"),
    }
}

fn text_in_xml(text: &str, style: u8, texts: &mut Vec<String>) -> (&'static str, String) {
    let escaped = |text: &str| -> String {
        let one = |sign: char| match sign {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' if style > 9 => "&#62;".to_owned(),
            '\r' => "_x000D_".to_owned(),
            // So that a text that looks like such an escape stays a text.
            '_' => "_x005F_".to_owned(),
            other => other.to_string(),
        };
        text.chars().map(one).collect()
    };
    let run = |text: &str| format!(r#"<t xml:space="preserve">{}</t>"#, escaped(text));
    match style % 4 {
        0 => (r#" t="inlineStr""#, format!("<is>{}</is>", run(text))),
        1 => (
            r#" t="str""#,
            format!("<f>A1&amp;B1</f>{}", value(&escaped(text))),
        ),
        kind => {
            let middle = text.char_indices().nth(1).map_or(0, |(at, _)| at);
            let (start, end) = text.split_at(middle);
            texts.push(if kind == 2 {
                format!("<si>{}</si>", run(text))
            } else {
                let aloud = "<rPh><t>read aloud</t></rPh>";
                format!(
                    "<si><r>{}</r><r><rPr><b/></rPr>{}</r>{aloud}</si>",
                    run(start),
                    run(end)
                )
            });
            (r#" t="s""#, value(&(texts.len() - 1).to_string()))
        }
    }
}

/// How a program writes the places of the cells.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Places {
    Said,
    /// Every cell stands after the one before, so the empty ones are there too.
    Counted,
    /// From the last one to the first, and one of them twice.
    Mixed,
}

/// A value and the way it is written.
type Row = Vec<(Value, u8)>;

#[derive(Debug, Clone)]
struct Random {
    /// The first column has the number of the row. Nothing at all is an empty row.
    rows: Vec<Option<Row>>,
    places: Places,
}

impl Random {
    fn table(&self) -> Vec<Row> {
        let header = ["Id", "a", "b", "c"].map(|name| (Value::Text(name.to_owned()), 0));
        let mut table = vec![header.to_vec()];
        for (row, number) in self.rows.iter().zip(1..) {
            table.push(row.as_ref().map_or_else(Vec::new, |row| {
                let id = (Value::Number(number * 1000), 0);
                std::iter::once(id).chain(row.iter().cloned()).collect()
            }));
        }
        table
    }

    fn as_csv(&self) -> Vec<u8> {
        let cell = |(value, _): &(Value, u8)| format!("\"{}\"", value.plain().replace('"', "\"\""));
        let row = |row: &Vec<_>| row.iter().map(cell).collect::<Vec<_>>().join(",") + "\n";
        self.table()
            .iter()
            .map(row)
            .collect::<String>()
            .into_bytes()
    }

    fn as_workbook(&self) -> Vec<u8> {
        let mut texts = Vec::new();
        let mut rows: Vec<String> = Vec::new();
        for (row, line) in self.table().iter().zip(1..) {
            let mut cells: Vec<String> = Vec::new();
            for ((value, style), letter) in row.iter().zip('A'..) {
                let (kind, inside) = value.stored(*style, &mut texts);
                let is_counted = self.places == Places::Counted;
                let place = if is_counted {
                    String::new()
                } else {
                    format!(r#" r="{letter}{line}""#)
                };
                if is_counted || *value != Value::Nothing {
                    cells.push(format!("<c{place}{kind}>{inside}</c>"));
                }
            }
            let place = if self.places == Places::Said {
                format!(r#" r="{line}""#)
            } else {
                String::new()
            };
            if self.places == Places::Mixed {
                cells.reverse();
            }
            rows.push(format!("<row{place}>{}</row>", cells.concat()));
        }
        if self.places == Places::Mixed {
            rows.push(r#"<row><c r="A1"><v>999</v></c></row>"#.to_owned());
            rows.reverse();
        }
        let rows = format!("<sheetData>{}</sheetData>", rows.concat());
        workbook(&[Sheet::new("Sheet1", &rows)], &texts)
    }
}

fn some_value() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Nothing),
        "[a-c0-9 .,_x&<>\"'\n\r\u{17C}]{0,7}".prop_map(Value::Text),
        "_x00[04][0-9A-D]_".prop_map(Value::Text),
        (-9_999_999..9_999_999i64).prop_map(Value::Number),
        any::<i32>().prop_map(|number| Value::Number(i64::from(number) * 1_000_000)),
        (1..=31u32, any::<bool>()).prop_map(|(day, is_noon)| Value::Day(day, is_noon)),
        (0..1440u32).prop_map(Value::Minute),
        any::<bool>().prop_map(Value::Logical),
    ]
}

fn some_table() -> impl Strategy<Value = Random> {
    let row = proptest::collection::vec((some_value(), 0..20u8), 3);
    let rows = proptest::collection::vec(proptest::option::weighted(0.9, row), 1..8);
    let places = prop_oneof![
        Just(Places::Said),
        Just(Places::Counted),
        Just(Places::Mixed)
    ];
    (rows, places).prop_map(|(rows, places)| Random { rows, places })
}

fn read(bytes: &[u8]) -> Result<File, ReadProblem> {
    let is_text = !bytes.starts_with(b"PK");
    let spec = InputSpec {
        separator: is_text.then_some(b','),
        ..InputSpec::default()
    };
    read_bytes(bytes, &spec, 1 << 20)
}

fn texts(file: &File) -> Vec<Vec<String>> {
    let table = &file.table;
    let row = |row| {
        let columns = 0..table.names().len();
        columns
            .map(|column| table.text(column, row).to_owned())
            .collect()
    };
    (0..table.rows()).map(row).collect()
}

fn by_id() -> CompareSpec {
    CompareSpec {
        rows: RowsBy::Key(vec!["Id".to_owned()]),
        ..CompareSpec::default()
    }
}

proptest! {
    #[test]
    fn a_workbook_is_the_same_table_as_its_csv(first in some_table(), places in some_table(), changes in any::<[bool; 8]>()) {
        let workbook = read(&first.as_workbook()).expect("a table");
        let csv = read(&first.as_csv()).expect("a table");
        prop_assert_eq!(texts(&workbook), texts(&csv));
        prop_assert_eq!(workbook.table.names(), csv.table.names());

        // Another number in some rows, and the workbook written by another program.
        let mut second = Random { places: places.places, ..first };
        let mut changed = 0;
        for (row, _) in second.rows.iter_mut().zip(changes).filter(|(_, is_changed)| *is_changed) {
            let numbers = row.iter_mut().flatten().filter_map(|(value, style)| match value {
                Value::Number(number) => Some((number, style)),
                _ => None,
            });
            changed += u64::from(numbers.map(|(number, style)| {
                *number += 1000;
                *style += 1;
            }).count() > 0);
        }
        for other in [second.as_workbook(), second.as_csv()] {
            let second = read(&other).expect("a table");
            for first in [first_again(&workbook), first_again(&csv)] {
                let second = first_again(&second);
                let comparison = Comparison { first, second, identical: false };
                let ledger = finish(&comparison, &by_id()).expect("a result").ledger;
                prop_assert_eq!(ledger.changed, changed);
                prop_assert_eq!(ledger.files.map(|file| file.alone), [0, 0]);
            }
        }
    }

    /// One wrong byte in a packed file is noticed, or it stood where nothing is said about the table.
    #[test]
    fn a_damaged_workbook_is_refused_or_the_same(
        table in some_table(),
        damages in proptest::collection::vec((any::<Index>(), any::<bool>(), 1..=255u8), 1..4),
        end in any::<Index>(),
    ) {
        let good = table.as_workbook();
        let expected = texts(&read(&good).expect("a table"));
        let mut bad = good.clone();
        // The list of the parts is at the end, and a random place is almost never in it.
        let list = good.len() - 700;
        for (place, is_in_list, change) in damages {
            let at = if is_in_list { list + place.index(700) } else { place.index(good.len()) };
            bad[at] ^= change;
        }
        if bad.starts_with(b"PK\x03\x04")
            && let Ok(file) = read(&bad) {
            prop_assert_eq!(texts(&file), expected);
        }
        let cut = 4 + end.index(good.len() - 4);
        prop_assert!(read(&good[..cut]).is_err());
    }
}

/// The same file once more. A table is large, so it cannot be copied by accident.
fn first_again(file: &File) -> File {
    File {
        table: file.table.clone(),
        notes: file.notes.clone(),
        layout: file.layout.clone(),
    }
}
