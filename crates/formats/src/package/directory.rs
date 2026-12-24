//! The list of the parts, which stands at the end of a ZIP file.

use std::ops::Range;

use compare_core::ReadProblem;
use memchr::memmem::FinderRev;

const LOCAL: &[u8] = b"PK\x03\x04";
const CENTRAL: &[u8] = b"PK\x01\x02";
const END: &[u8] = b"PK\x05\x06";
const LARGE_END: &[u8] = b"PK\x06\x06";
const LARGE_PLACE: &[u8] = b"PK\x06\x07";

/// The end of the file without its comment, and the most a comment can take.
const END_LENGTH: usize = 22;
const COMMENT: usize = u16::MAX as usize;
/// Before the end of a large file stands where its larger end is.
const LARGE_PLACE_LENGTH: usize = 20;
const CENTRAL_LENGTH: usize = 46;
const LOCAL_LENGTH: usize = 30;
/// The field with the numbers that do not fit into four bytes.
const LARGE_FIELD: u16 = 1;
/// A number that stands in the field for large ones.
const ELSEWHERE: u64 = u32::MAX as u64;

/// What the list says about one part.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    start: u64,
    packed: u64,
    pub size: u64,
    pub sum: u32,
    pub packing: Packing,
    pub is_locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    Stored,
    Deflated,
    /// No spreadsheet uses any other one.
    Unknown,
}

/// The parts by their names, in the order of the list. When two have one name, the later one is the
/// newer one.
pub type List = Vec<(String, Entry)>;

pub fn read(bytes: &[u8]) -> Result<List, ReadProblem> {
    let end = find_end(bytes).ok_or(ReadProblem::CutOff)?;
    entries(bytes, end).ok_or(ReadProblem::Damaged { part: None })
}

fn find_end(bytes: &[u8]) -> Option<usize> {
    let from = bytes.len().saturating_sub(END_LENGTH + COMMENT);
    let tail = &bytes[from..];
    // The comment can hold the same four signs, so the length has to fit too.
    FinderRev::new(END)
        .rfind_iter(tail)
        .map(|at| from + at)
        .find(|&at| {
            let comment = short(bytes, at + 20);
            comment.is_some_and(|comment| at + END_LENGTH + usize::from(comment) <= bytes.len())
        })
}

fn entries(bytes: &[u8], end: usize) -> Option<List> {
    let (mut count, mut at) = (
        u64::from(short(bytes, end + 10)?),
        u64::from(long(bytes, end + 16)?),
    );
    if (count == u64::from(u16::MAX) || at == ELSEWHERE)
        && let Some(large) = large_end(bytes, end)
    {
        (count, at) = (huge(bytes, large + 32)?, huge(bytes, large + 48)?);
    }
    // Every entry takes some bytes, so a count that cannot be true asks for no memory.
    let most = bytes.len() / CENTRAL_LENGTH;
    let count = usize::try_from(count).ok().filter(|&count| count <= most)?;
    let mut entries = Vec::with_capacity(count);
    let mut at = usize::try_from(at).ok()?;
    for _ in 0..count {
        let (name, entry, next) = entry(bytes, at)?;
        entries.push((name, entry));
        at = next;
    }
    Some(entries)
}

fn large_end(bytes: &[u8], end: usize) -> Option<usize> {
    let place = end.checked_sub(LARGE_PLACE_LENGTH)?;
    begins(bytes, place, LARGE_PLACE)?;
    let large = usize::try_from(huge(bytes, place + 8)?).ok()?;
    begins(bytes, large, LARGE_END)?;
    Some(large)
}

/// One part, and where the next one starts in the list.
fn entry(bytes: &[u8], at: usize) -> Option<(String, Entry, usize)> {
    begins(bytes, at, CENTRAL)?;
    let length = |offset| short(bytes, at + offset).map(usize::from);
    let (name, extra, comment) = (length(28)?, length(30)?, length(32)?);
    let name_at = at + CENTRAL_LENGTH;
    let extra_at = name_at + name;
    let mut numbers = [
        u64::from(long(bytes, at + 24)?),
        u64::from(long(bytes, at + 20)?),
        u64::from(long(bytes, at + 42)?),
    ];
    if numbers.contains(&ELSEWHERE) {
        let field = large_field(bytes.get(extra_at..extra_at + extra)?);
        // Only those that did not fit stand there, in this order.
        let mut large = field.as_chunks().0.iter().copied().map(u64::from_le_bytes);
        for number in numbers.iter_mut().filter(|number| **number == ELSEWHERE) {
            *number = large.next().unwrap_or(*number);
        }
    }
    let [size, packed, start] = numbers;
    let entry = Entry {
        start,
        packed,
        size,
        sum: long(bytes, at + 16)?,
        packing: match short(bytes, at + 10)? {
            0 => Packing::Stored,
            8 => Packing::Deflated,
            _ => Packing::Unknown,
        },
        is_locked: short(bytes, at + 8)? & 1 != 0,
    };
    let name = String::from_utf8_lossy(bytes.get(name_at..extra_at)?).into_owned();
    Some((name, entry, extra_at + extra + comment))
}

fn large_field(mut extra: &[u8]) -> &[u8] {
    while let (Some(kind), Some(length)) = (short(extra, 0), short(extra, 2)) {
        let end = 4 + usize::from(length);
        let Some(field) = extra.get(4..end) else {
            break;
        };
        if kind == LARGE_FIELD {
            return field;
        }
        extra = &extra[end..];
    }
    &[]
}

impl Entry {
    /// Where the packed content is. Before it the file says once more what the list says, and only
    /// the length of that is not in the list.
    pub fn content(&self, bytes: &[u8]) -> Option<Range<usize>> {
        let at = usize::try_from(self.start).ok()?;
        begins(bytes, at, LOCAL)?;
        let (name, extra) = (short(bytes, at + 26)?, short(bytes, at + 28)?);
        let start = at + LOCAL_LENGTH + usize::from(name) + usize::from(extra);
        let end = start.checked_add(usize::try_from(self.packed).ok()?)?;
        (end <= bytes.len()).then_some(start..end)
    }
}

fn begins(bytes: &[u8], at: usize, signature: &[u8]) -> Option<()> {
    bytes.get(at..)?.starts_with(signature).then_some(())
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    let bytes = bytes.get(at..at.checked_add(2)?)?;
    bytes.try_into().ok().map(u16::from_le_bytes)
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(4)?)?;
    bytes.try_into().ok().map(u32::from_le_bytes)
}

fn huge(bytes: &[u8], at: usize) -> Option<u64> {
    let bytes = bytes.get(at..at.checked_add(8)?)?;
    bytes.try_into().ok().map(u64::from_le_bytes)
}
