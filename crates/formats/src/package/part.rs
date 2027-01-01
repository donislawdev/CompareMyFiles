//! One part of a packed file, unpacked in portions as it is read.
//!
//! A reader that comes to the end without an error had every byte: the length and the checksum are
//! compared before the end is said.

use std::io::{self, BufRead, ErrorKind, Read};
use std::ops::Range;
use std::sync::Arc;

use encoding_rs::{Decoder, UTF_16BE, UTF_16LE};
use flate2::{Crc, Decompress, FlushDecompress, Status};

use super::directory::{Entry, Packing};

/// Stays in the fast memory of the processor.
const PORTION: usize = 64 << 10;
pub struct Part {
    bytes: Arc<Vec<u8>>,
    /// What is still packed.
    packed: Range<usize>,
    /// Nothing when the part is not packed at all.
    unpacking: Option<Decompress>,
    portion: Vec<u8>,
    /// Where the part of the portion starts that nobody took yet.
    from: usize,
    /// Everything was unpacked and checked.
    is_ended: bool,
    check: Check,
    letters: Letters,
    /// How much may still be unpacked before [`Part::allow`] is called again.
    allowed: usize,
}

/// What the list of the parts says about this one.
struct Check {
    /// Bytes that should still come.
    left: u64,
    sum: Crc,
    expected_sum: u32,
}

impl Check {
    fn add(&mut self, portion: &[u8], is_ended: bool) -> io::Result<()> {
        self.sum.update(portion);
        let unpacked = portion.len() as u64;
        self.left = self.left.checked_sub(unpacked).ok_or_else(damaged)?;
        if is_ended && (self.left > 0 || self.sum.sum() != self.expected_sum) {
            return Err(damaged());
        }
        Ok(())
    }
}

/// How the text of the part is saved.
enum Letters {
    /// Nobody looked yet.
    Unseen,
    Utf8,
    Utf16(Decoder),
}

impl Part {
    /// Nothing when it is packed in a way that spreadsheets do not use.
    pub fn new(bytes: Arc<Vec<u8>>, packed: Range<usize>, entry: &Entry) -> Option<Self> {
        let unpacking = match entry.packing {
            Packing::Stored => None,
            Packing::Deflated => Some(Decompress::new(false)),
            Packing::Unknown => return None,
        };
        Some(Self {
            bytes,
            packed,
            unpacking,
            portion: Vec::with_capacity(PORTION),
            from: 0,
            is_ended: false,
            check: Check {
                left: entry.size,
                sum: Crc::new(),
                expected_sum: entry.sum,
            },
            letters: Letters::Unseen,
            allowed: usize::MAX,
        })
    }

    /// Stops the reader with an error after so many bytes. Without it one value of a hostile file
    /// could take all the memory.
    pub const fn allow(&mut self, bytes: usize) {
        self.allowed = bytes;
    }

    /// Unpacks the next portion, which can be empty.
    fn unpack(&mut self) -> io::Result<()> {
        self.portion.clear();
        self.from = 0;
        let packed = &self.bytes[self.packed.clone()];
        let taken = match &mut self.unpacking {
            None => {
                let taken = packed.len().min(PORTION);
                self.portion.extend_from_slice(&packed[..taken]);
                self.is_ended = taken == packed.len();
                taken
            }
            Some(unpacking) => {
                let before = unpacking.total_in();
                let none = FlushDecompress::None;
                let status = unpacking.decompress_vec(packed, &mut self.portion, none);
                self.is_ended = status.map_err(|_| damaged())? == Status::StreamEnd;
                usize::try_from(unpacking.total_in() - before).map_err(|_| damaged())?
            }
        };
        self.packed.start += taken;
        if !self.is_ended && taken == 0 && self.portion.is_empty() {
            // The packed content ends too early.
            return Err(damaged());
        }
        self.check.add(&self.portion, self.is_ended)?;
        self.allowed = self
            .allowed
            .checked_sub(self.portion.len())
            .ok_or_else(|| io::Error::from(ErrorKind::FileTooLarge))?;
        self.decode()
    }

    /// The parts are XML, which is UTF-8 or UTF-16 and says which one with its first bytes.
    fn decode(&mut self) -> io::Result<()> {
        if matches!(self.letters, Letters::Unseen) {
            self.letters = match &self.portion[..] {
                [0xFF, 0xFE, ..] | [b'<', 0, ..] => Letters::Utf16(UTF_16LE.new_decoder()),
                [0xFE, 0xFF, ..] | [0, b'<', ..] => Letters::Utf16(UTF_16BE.new_decoder()),
                [0xEF, 0xBB, 0xBF, ..] => {
                    self.from = 3;
                    Letters::Utf8
                }
                _ => Letters::Utf8,
            };
        }
        if let Letters::Utf16(decoder) = &mut self.letters {
            let longest = decoder.max_utf8_buffer_length(self.portion.len());
            let mut text = String::with_capacity(longest.ok_or_else(damaged)?);
            let (_, _, is_broken) =
                decoder.decode_to_string(&self.portion, &mut text, self.is_ended);
            if is_broken {
                return Err(damaged());
            }
            self.portion = text.into_bytes();
        }
        Ok(())
    }
}

impl BufRead for Part {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        while self.from >= self.portion.len() && !self.is_ended {
            self.unpack()?;
        }
        Ok(&self.portion[self.from..])
    }

    fn consume(&mut self, amount: usize) {
        self.from += amount;
    }
}

impl Read for Part {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let ready = self.fill_buf()?;
        let amount = ready.len().min(buffer.len());
        buffer[..amount].copy_from_slice(&ready[..amount]);
        self.consume(amount);
        Ok(amount)
    }
}

fn damaged() -> io::Error {
    ErrorKind::InvalidData.into()
}
