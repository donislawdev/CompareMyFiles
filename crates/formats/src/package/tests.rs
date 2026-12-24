use std::io::{Cursor, Read, Write};

use proptest::prelude::*;
use proptest::sample::Index;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::*;

/// A file packed by another program.
fn packed(parts: &[(&str, &[u8])], method: CompressionMethod, is_large: bool) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .set_comment("PK\x05\x06 is not the end")
        .expect("a short comment");
    for (name, content) in parts {
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .large_file(is_large);
        writer.start_file(*name, options).expect("in memory");
        writer.write_all(content).expect("in memory");
    }
    writer.finish().expect("in memory").into_inner()
}

fn content(bytes: &[u8], name: &str) -> Result<Vec<u8>, ReadProblem> {
    let mut part = Package::open(bytes.to_vec())?.part(name)?;
    let mut content = Vec::new();
    part.read_to_end(&mut content)
        .map_err(|_| ReadProblem::Damaged { part: None })?;
    Ok(content)
}

const LONG: &[u8] = &[b'x'; 200_000];

#[test]
fn a_part_comes_back_whole_however_it_was_packed() {
    let parts = [("xl/Sheet.xml", LONG), ("a.xml", b"<a/>"), ("empty", b"")];
    for method in [CompressionMethod::Stored, CompressionMethod::Deflated] {
        for is_large in [false, true] {
            let bytes = packed(&parts, method, is_large);
            for (name, expected) in parts {
                assert_eq!(content(&bytes, name).as_deref(), Ok(expected), "{name}");
            }
            for name in ["XL/sheet.xml", "/xl/Sheet.xml", "xl\\sheet.xml"] {
                assert_eq!(content(&bytes, name).as_deref(), Ok(LONG), "{name}");
            }
        }
    }
}

#[test]
fn what_is_missing_or_locked_has_its_own_name() {
    let good = packed(&[("a.xml", b"<a/>")], CompressionMethod::Deflated, false);
    let part = "b.xml".to_owned();
    assert_eq!(
        content(&good, "b.xml"),
        Err(ReadProblem::MissingPart { part })
    );
    assert_eq!(
        content(&good[..good.len() - 40], "a.xml"),
        Err(ReadProblem::CutOff)
    );
    let list = memchr::memmem::find(&good, b"PK\x01\x02").expect("a list");
    let mut locked = good.clone();
    locked[list + 8] |= 1;
    assert_eq!(content(&locked, "a.xml"), Err(ReadProblem::Locked));
    let part = || Some("a.xml".to_owned());
    let mut unknown = good.clone();
    unknown[list + 10] = 12;
    assert_eq!(
        content(&unknown, "a.xml"),
        Err(ReadProblem::Damaged { part: part() })
    );
    // A length of many gigabytes takes no memory: the first byte too many or too few is noticed.
    let mut endless = good.clone();
    endless[list + 27] = 1;
    assert_eq!(
        content(&endless, "a.xml"),
        Err(ReadProblem::Damaged { part: None })
    );
    endless[list + 27] = 0xF0;
    let mut package = Package::open(endless).expect("a list of parts");
    package.entries.get_mut("a.xml").expect("a part").size = LARGEST + 1;
    assert_eq!(package.part("a.xml").err(), Some(ReadProblem::TooLarge));
}

#[test]
fn a_part_says_utf_16_with_its_first_bytes() {
    let text = "<a>\u{17C}\u{1F600}</a>".repeat(20_000);
    let saved = |to_bytes: fn(u16) -> [u8; 2], mark: &str| -> Vec<u8> {
        let units = mark.encode_utf16().chain(text.encode_utf16());
        units.flat_map(to_bytes).collect()
    };
    let with_mark = [b"\xEF\xBB\xBF", text.as_bytes()].concat();
    for bytes in [
        saved(u16::to_le_bytes, "\u{FEFF}"),
        saved(u16::to_be_bytes, "\u{FEFF}"),
        saved(u16::to_le_bytes, ""),
        saved(u16::to_be_bytes, ""),
        with_mark,
        text.clone().into_bytes(),
    ] {
        let file = packed(&[("a.xml", &bytes)], CompressionMethod::Deflated, false);
        assert!(content(&file, "a.xml") == Ok(text.clone().into_bytes()));
    }
    // Half of a letter at the end.
    let mut half = saved(u16::to_le_bytes, "\u{FEFF}");
    half.pop();
    let file = packed(&[("a.xml", &half)], CompressionMethod::Deflated, false);
    assert!(content(&file, "a.xml").is_err());
}

#[test]
fn a_part_stops_where_its_reader_said() {
    let file = packed(&[("a.xml", LONG)], CompressionMethod::Deflated, false);
    let mut part = Package::open(file)
        .expect("a package")
        .part("a.xml")
        .expect("a part");
    part.allow(100_000);
    let error = part.read_to_end(&mut Vec::new()).expect_err("too much");
    assert_eq!(error.kind(), std::io::ErrorKind::FileTooLarge);
}

proptest! {
    /// Whatever the bytes are, there is an answer, and what this reader takes from a damaged file is
    /// what the other one takes from the whole one.
    #[test]
    fn damaged_bytes_never_become_other_content(
        parts in proptest::collection::vec("[a-c]{1,40}", 1..5),
        is_stored: bool,
        damages in proptest::collection::vec((any::<Index>(), any::<u8>()), 0..4),
    ) {
        let names: Vec<String> = (0..parts.len()).map(|number| format!("part{number}.xml")).collect();
        let pairs: Vec<(&str, &[u8])> = names.iter().zip(&parts).map(|(name, part)| (&name[..], part.as_bytes())).collect();
        let method = if is_stored { CompressionMethod::Stored } else { CompressionMethod::Deflated };
        let good = packed(&pairs, method, false);
        let mut other = ZipArchive::new(Cursor::new(good.clone())).expect("a package");
        let mut bad = good;
        for (place, byte) in damages {
            let at = place.index(bad.len());
            bad[at] = byte;
        }
        for (name, _) in pairs {
            let mut expected = Vec::new();
            other.by_name(name).expect("a part").read_to_end(&mut expected).expect("whole");
            if let Ok(found) = content(&bad, name) {
                prop_assert_eq!(found, expected);
            }
        }
    }
}
