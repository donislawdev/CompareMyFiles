//! The public files of the repository.

use std::fs;
use std::path::{Path, PathBuf};

/// Awkward files made for the tests. They are data, and strange on purpose.
const DATA: &str = "tests/files";

/// A text file. Its path starts at the root and uses `/` on every system.
pub struct Source {
    pub path: String,
    pub text: String,
}

impl Source {
    /// A file that is not there, for a guard to prove itself on.
    #[must_use]
    pub fn new(path: &str, text: &str) -> Self {
        Self {
            path: path.into(),
            text: text.into(),
        }
    }

    /// The folder of the crate it belongs to.
    #[must_use]
    pub fn home(&self) -> &str {
        self.path
            .split_once("/src/")
            .map_or(&self.path, |(home, _)| home)
    }

    #[must_use]
    pub fn is(&self, extensions: &[&str]) -> bool {
        self.path
            .rsplit_once('.')
            .is_some_and(|(_, end)| extensions.contains(&end))
    }

    /// Whether only the tests are compiled from it. `hygiene.rs` holds the names to this.
    #[must_use]
    pub fn is_test(&self) -> bool {
        ["/tests/", "/test/"]
            .iter()
            .any(|folder| self.path.contains(folder))
            || self.path.ends_with("/tests.rs")
    }
}

#[must_use]
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads a file that has to be there.
///
/// # Panics
/// When it is not, because then the guard that asked has nothing to look at.
#[must_use]
pub fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every public text file with one of these extensions, in a fixed order.
///
/// A scan that finds nothing to read finds no mistakes either, so it says how many files it
/// expects at least.
///
/// `.gitignore` ignores everything and then names what is public, so it is also the list of
/// places to look at. A folder made public later is read without a change here.
///
/// # Panics
/// When there are fewer files, or when a folder cannot be read.
#[must_use]
pub fn sources(extensions: &[&str], at_least: usize) -> Vec<Source> {
    let rules = read(".gitignore");
    let ignored: Vec<&str> = rules
        .lines()
        .filter(|rule| !rule.starts_with(['!', '#', '/']))
        .filter_map(|rule| rule.strip_suffix('/'))
        .collect();
    let mut found = Vec::new();
    let mut waiting: Vec<String> = rules
        .lines()
        .filter_map(|rule| rule.strip_prefix("!/"))
        .map(str::to_owned)
        .collect();
    while let Some(path) = waiting.pop() {
        let path = path.trim_end_matches('/').to_owned();
        let place = root().join(&path);
        if path == DATA {
            continue;
        }
        if place.is_dir() {
            for entry in fs::read_dir(&place).unwrap_or_else(|e| panic!("{path}: {e}")) {
                let name = entry.expect("an entry of a folder").file_name();
                let name = name.to_str().expect("a name in UTF-8");
                if !ignored.contains(&name) {
                    waiting.push(format!("{path}/{name}"));
                }
            }
            continue;
        }
        let mut source = Source {
            path,
            text: String::new(),
        };
        if source.is(extensions) {
            source.text = read(&source.path);
            found.push(source);
        }
    }
    assert!(
        found.len() >= at_least,
        "only {} files were read",
        found.len()
    );
    found.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    found
}
