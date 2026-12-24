//! Workbooks written here and packed by another program, so the reader is not its own judge.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
/// `s="1"` is a day, `s="2"` a time and `s="3"` hours that go on after 24.
const STYLES: &str = r#"<numFmts count="2"><numFmt numFmtId="164" formatCode="d\.mm\.yyyy"/><numFmt numFmtId="165" formatCode="[h]:mm"/></numFmts>
<cellStyleXfs count="1"><xf numFmtId="14"/></cellStyleXfs>
<cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="20"/><xf numFmtId="165"/></cellXfs>"#;

/// One sheet: its name, its state and the XML between its rows.
#[derive(Clone, Copy)]
pub struct Sheet<'a> {
    pub name: &'a str,
    pub state: &'a str,
    pub rows: &'a str,
}

impl<'a> Sheet<'a> {
    pub fn new(name: &'a str, rows: &'a str) -> Self {
        Self {
            name,
            state: "visible",
            rows,
        }
    }
}

/// A workbook with one sheet.
pub fn one_sheet(rows: &str) -> Vec<u8> {
    workbook(&[Sheet::new("Sheet1", rows)], &[])
}

/// A workbook with these sheets, and with texts that their cells give by number.
pub fn workbook(sheets: &[Sheet], texts: &[String]) -> Vec<u8> {
    let mut parts = vec![
        ("[Content_Types].xml".to_owned(), "<Types/>".to_owned()),
        (
            "_rels/.rels".to_owned(),
            relations(&[("rId1", "officeDocument", "xl/workbook.xml")]),
        ),
        (
            "xl/styles.xml".to_owned(),
            format!(r#"<styleSheet xmlns="{MAIN}">{STYLES}</styleSheet>"#),
        ),
        (
            "xl/sharedStrings.xml".to_owned(),
            format!(r#"<sst xmlns="{MAIN}">{}</sst>"#, texts.concat()),
        ),
    ];
    let mut names = String::new();
    let mut targets = vec![
        ("rId1001".to_owned(), "styles", "styles.xml".to_owned()),
        (
            "rId1002".to_owned(),
            "sharedStrings",
            "sharedStrings.xml".to_owned(),
        ),
    ];
    for (sheet, number) in sheets.iter().zip(1..) {
        let Sheet { name, state, rows } = sheet;
        names += &format!(
            r#"<sheet name="{name}" sheetId="{number}" state="{state}" r:id="rId{number}"/>"#
        );
        let target = format!("worksheets/sheet{number}.xml");
        let xml = format!(r#"<worksheet xmlns="{MAIN}">{rows}</worksheet>"#);
        parts.push((format!("xl/{target}"), xml));
        targets.push((format!("rId{number}"), "worksheet", target));
    }
    let targets: Vec<(&str, &str, &str)> = targets
        .iter()
        .map(|(id, kind, target)| (&id[..], *kind, &target[..]))
        .collect();
    parts.push(("xl/_rels/workbook.xml.rels".to_owned(), relations(&targets)));
    let book = format!(
        r#"<workbook xmlns="{MAIN}" xmlns:r="{RELATIONS}"><sheets>{names}</sheets></workbook>"#
    );
    parts.push(("xl/workbook.xml".to_owned(), book));
    pack(&parts)
}

fn relations(all: &[(&str, &str, &str)]) -> String {
    let one = |(id, kind, target): &(&str, &str, &str)| {
        format!(r#"<Relationship Id="{id}" Type="{RELATIONS}/{kind}" Target="{target}"/>"#)
    };
    let all: String = all.iter().map(one).collect();
    format!(r#"<Relationships xmlns="{PACKAGE}">{all}</Relationships>"#)
}

pub fn pack(parts: &[(String, String)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (number, (name, text)) in parts.iter().enumerate() {
        // Both ways to pack a part are in every workbook.
        let method = [CompressionMethod::Deflated, CompressionMethod::Stored][number % 2];
        let options = SimpleFileOptions::default().compression_method(method);
        writer
            .start_file(name.as_str(), options)
            .expect("in memory");
        writer.write_all(text.as_bytes()).expect("in memory");
    }
    writer.finish().expect("in memory").into_inner()
}
