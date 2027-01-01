//! A packed file from the inside. XLSX and the other formats of office programs are ZIP archives with
//! a few parts in them.
//!
//! Read here and not by a library, because only a little of ZIP is needed: the list of the parts and
//! two ways to pack them. In exchange no part can be read without its checksum, and what is wrong
//! has a name.

mod directory;
mod part;

use std::collections::HashMap;
use std::sync::Arc;

use compare_core::ReadProblem;
use directory::Entry;
pub use part::Part;

/// More than this is no part of a workbook that a person made.
const LARGEST: u64 = 16 << 30;
/// The same for the parts that say how the others are put together.
const LARGEST_SMALL: u64 = 256 << 20;

pub struct Package {
    bytes: Arc<Vec<u8>>,
    entries: HashMap<String, Entry>,
}

impl Package {
    /// # Errors
    /// `CutOff` without the list of the parts, which stands at the end of the file, and `Damaged`
    /// when the list is not in order.
    pub fn open(bytes: Vec<u8>) -> Result<Self, ReadProblem> {
        let entries = directory::read(&bytes)?;
        let mut package = Self {
            bytes: Arc::new(bytes),
            entries: HashMap::with_capacity(entries.len()),
        };
        for (name, entry) in entries {
            package.entries.insert(known_as(&name), entry);
        }
        Ok(package)
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(&known_as(name))
    }

    /// # Errors
    /// `MissingPart`, `Locked`, `TooLarge`, and `Damaged` when it is not where the list says.
    pub fn part(&self, name: &str) -> Result<Part, ReadProblem> {
        self.part_up_to(LARGEST, name)
    }

    /// The same for a part that is read in one go.
    pub fn small_part(&self, name: &str) -> Result<Part, ReadProblem> {
        self.part_up_to(LARGEST_SMALL, name)
    }

    fn part_up_to(&self, largest: u64, name: &str) -> Result<Part, ReadProblem> {
        let entry = self
            .entries
            .get(&known_as(name))
            .ok_or_else(|| ReadProblem::MissingPart {
                part: name.to_owned(),
            })?;
        if entry.is_locked {
            return Err(ReadProblem::Locked);
        }
        if entry.size > largest {
            return Err(ReadProblem::TooLarge);
        }
        let part = entry
            .content(&self.bytes)
            .and_then(|range| Part::new(Arc::clone(&self.bytes), range, entry));
        part.ok_or_else(|| ReadProblem::Damaged {
            part: Some(name.to_owned()),
        })
    }
}

/// Office programs do not tell capital letters in the names of parts, and some of them write the path
/// as in Windows or from the root.
fn known_as(name: &str) -> String {
    let name = name.replace('\\', "/").to_ascii_lowercase();
    name.trim_start_matches('/').to_owned()
}

#[cfg(test)]
mod tests;
