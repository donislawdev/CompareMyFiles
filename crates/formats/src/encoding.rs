//! How the letters of a file are saved.

use std::borrow::Cow;

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use compare_core::Kind;
use encoding_rs::{UTF_8, UTF_16BE, UTF_16LE};
use memchr::{memchr2, memrchr2};

/// A way to save letters as bytes. The names are those browsers use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoding(pub(crate) &'static encoding_rs::Encoding);

impl Encoding {
    /// Knows the usual other names too, such as `cp1250` and `latin2`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        encoding_rs::Encoding::for_label_no_replacement(name.as_bytes()).map(Self)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        self.0.name()
    }

    #[must_use]
    pub fn is_utf_8(self) -> bool {
        self.0 == UTF_8
    }

    /// The encoding named by a mark at the start of the file. No table starts with one by chance.
    pub(crate) fn marked(bytes: &[u8]) -> Option<Self> {
        encoding_rs::Encoding::for_bom(bytes).map(|(encoding, _)| Self(encoding))
    }

    pub(crate) fn decode(self, bytes: &[u8]) -> Cow<'_, str> {
        self.0.decode_with_bom_removal(bytes).0
    }
}

/// The library that recognises an older encoding reads 5 MB in a second (measured on
/// 2026-12-23), so it gets only lines that can tell it something, and only this much of them.
/// About a hundred lines with different words are enough for it to be right.
const CLUES: usize = 32 << 10;
/// A line can be as long as the file.
const BEFORE_A_CLUE: usize = 200;
/// So many lines that are wrong in UTF-8, and fewer letters that are right, settle it.
const ENOUGH: u64 = 1000;

/// What the bytes say about the encoding. In an older encoding almost no letter outside
/// ASCII happens to be right in UTF-8, so counting both shows which one it is, also when
/// a file in UTF-8 is damaged in a few places.
///
/// The answer does not depend on where the file was cut into pieces.
#[derive(Default)]
pub struct Letters {
    /// Letters outside ASCII that are right in UTF-8.
    right: u64,
    /// Lines with something that is not.
    wrong: u64,
    /// Such lines.
    clues: Vec<u8>,
    /// The line that is read now is such a line.
    in_clue: bool,
    /// The end of what was read of this line, as long as everything in it is right.
    before: Vec<u8>,
    /// The start of a letter whose rest is in the next piece.
    cut: Vec<u8>,
}

impl Letters {
    pub fn take(&mut self, piece: &[u8]) {
        let mut rest = self.join_cut(piece);
        while !rest.is_empty() && !self.are_settled() {
            rest = if self.in_clue {
                self.rest_of_clue(rest)
            } else {
                self.right_part(rest)
            };
        }
    }

    /// Nothing that follows would change the answer.
    pub const fn are_settled(&self) -> bool {
        self.wrong >= ENOUGH && self.wrong > self.right && !self.in_clue
    }

    /// The encoding of the file, and whether it is only a guess. `sample` is how the file starts.
    pub fn encoding(mut self, sample: &[u8]) -> Result<(Encoding, bool), Kind> {
        let sure = |encoding| Ok((Encoding(encoding), false));
        let (even, odd) = zeros(sample);
        // Signs, digits and line ends take two bytes in UTF-16, and one of them is zero.
        let many = |zeros: usize, of: usize| zeros > 0 && zeros * 10 >= of;
        let pairs = sample.len() / 2;
        if many(odd, pairs) && even * 10 < odd {
            return sure(UTF_16LE);
        }
        if many(even, pairs) && odd * 10 < even {
            return sure(UTF_16BE);
        }
        if !self.cut.is_empty() {
            self.begin_clue();
        }
        let is_utf_8 = self.wrong == 0 || self.right > self.wrong;
        // Zeros appear in a damaged file and in one that was never a text.
        if many(even + odd, sample.len()) || (even + odd > 0 && !is_utf_8) {
            return Err(Kind::NotText);
        }
        if is_utf_8 {
            return sure(UTF_8);
        }
        let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
        detector.feed(&self.clues, true);
        Ok((Encoding(detector.guess(None, Utf8Detection::Deny)), true))
    }

    /// Finishes a letter that began in the piece before. Returns what is left of this one.
    fn join_cut<'a>(&mut self, piece: &'a [u8]) -> &'a [u8] {
        let mut rest = piece;
        while !self.cut.is_empty() {
            let Some((&next, after)) = rest.split_first() else {
                break;
            };
            self.cut.push(next);
            if is_cut(&self.cut) {
                rest = after;
            } else if std::str::from_utf8(&self.cut).is_ok() {
                let letter = std::mem::take(&mut self.cut);
                self.remember(&letter);
                rest = after;
            } else {
                self.cut.pop();
                self.begin_clue();
            }
        }
        rest
    }

    /// Reads as far as everything is right. Returns what is left.
    fn right_part<'a>(&mut self, bytes: &'a [u8]) -> &'a [u8] {
        let (good, bad) = bytes.split_at(encoding_rs::Encoding::utf8_valid_up_to(bytes));
        self.remember(good);
        if is_cut(bad) {
            self.cut.extend_from_slice(bad);
            return &[];
        }
        if !bad.is_empty() {
            self.begin_clue();
        }
        bad
    }

    fn remember(&mut self, good: &[u8]) {
        self.right += good
            .iter()
            .map(|&byte| u64::from(byte >= 0xC0))
            .sum::<u64>();
        let line = memrchr2(b'\n', b'\r', good).map_or(good, |at| {
            self.before.clear();
            &good[at + 1..]
        });
        let needed = &line[line.len().saturating_sub(BEFORE_A_CLUE)..];
        self.before.extend_from_slice(needed);
        let extra = self.before.len().saturating_sub(BEFORE_A_CLUE);
        self.before.drain(..extra);
    }

    fn begin_clue(&mut self) {
        self.wrong += 1;
        self.in_clue = true;
        for part in [
            std::mem::take(&mut self.before),
            std::mem::take(&mut self.cut),
        ] {
            self.add_clue(&part);
        }
    }

    fn rest_of_clue<'a>(&mut self, bytes: &'a [u8]) -> &'a [u8] {
        let line_end = memchr2(b'\n', b'\r', bytes);
        let (line, rest) = bytes.split_at(line_end.map_or(bytes.len(), |at| at + 1));
        self.add_clue(line);
        self.in_clue = line_end.is_none();
        rest
    }

    fn add_clue(&mut self, bytes: &[u8]) {
        let room = CLUES - self.clues.len();
        self.clues
            .extend_from_slice(&bytes[..bytes.len().min(room)]);
    }
}

/// Bytes that are zero, at even places and at odd ones.
fn zeros(bytes: &[u8]) -> (usize, usize) {
    bytes.chunks(2).fold((0, 0), |(even, odd), pair| {
        let odd_one = pair.get(1) == Some(&0);
        (even + usize::from(pair[0] == 0), odd + usize::from(odd_one))
    })
}

/// Whether these bytes start a letter in UTF-8 and end before it does.
fn is_cut(bytes: &[u8]) -> bool {
    bytes.len() < 4
        && std::str::from_utf8(bytes)
            .is_err_and(|e| e.valid_up_to() == 0 && e.error_len().is_none())
}
