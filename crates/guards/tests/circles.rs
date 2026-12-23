//! Modules of a crate do not use each other in a circle. In a circle no part can be understood,
//! tested or replaced without all the others, and it grows with every shortcut.

use std::collections::{BTreeMap, BTreeSet};

use guards::code::{Word, shipped, words};
use guards::repo::{Source, sources};
use quote::ToTokens;

/// The module a file is, such as `say/result`. The root of a crate is the empty name.
fn module(source: &Source) -> String {
    let inside = source
        .path
        .split_once("/src/")
        .map_or("", |(_, inside)| inside);
    let name = inside.trim_end_matches(".rs").trim_end_matches("/mod");
    if ["lib", "main", "mod"].contains(&name) {
        String::new()
    } else {
        name.to_owned()
    }
}

fn parent(module: &str) -> String {
    module
        .rsplit_once('/')
        .map_or(String::new(), |(parent, _)| parent.to_owned())
}

/// One crate: its modules, what each of them says, and names the root only passes on.
struct Crate {
    modules: BTreeMap<String, Vec<Word>>,
    /// `pub use cells::Cells` in the root makes `crate::Cells` mean the module `cells`.
    passed_on: BTreeMap<String, String>,
}

impl Crate {
    fn new(files: &[&Source]) -> Self {
        let words_of = |file: &Source| -> Vec<Word> {
            shipped(file)
                .iter()
                .flat_map(|item| words(&item.to_token_stream()))
                .collect()
        };
        let modules: BTreeMap<_, _> = files.iter().map(|f| (module(f), words_of(f))).collect();
        let root = modules.get("").into_iter().flatten();
        let passed_on = root
            .filter_map(|word| {
                let first = word.path.first()?;
                modules
                    .contains_key(first)
                    .then(|| (word.text.clone(), first.clone()))
            })
            .collect();
        Self { modules, passed_on }
    }

    /// The module a word leads to, when it leads into this crate.
    fn target(&self, from: &str, word: &Word) -> Option<String> {
        let mut steps = word
            .path
            .iter()
            .chain([&word.text])
            .map(String::as_str)
            .peekable();
        let mut at = match steps.next()? {
            "crate" => String::new(),
            "super" => parent(from),
            _ => return None,
        };
        while steps.next_if_eq(&"super").is_some() {
            at = parent(&at);
        }
        let from_root = steps.peek().filter(|_| at.is_empty()).copied();
        let mut deepest = None;
        for step in steps {
            at = if at.is_empty() {
                step.to_owned()
            } else {
                format!("{at}/{step}")
            };
            if self.modules.contains_key(&at) {
                deepest = Some(at.clone());
            }
        }
        deepest.or_else(|| self.passed_on.get(from_root?).cloned())
    }

    fn uses(&self, from: &str) -> BTreeSet<String> {
        // A module and what is inside it belong together, so between them there is no circle.
        let inside = |a: &str, b: &str| format!("{a}/").starts_with(&format!("{b}/"));
        let targets = self.modules[from]
            .iter()
            .filter_map(|word| self.target(from, word));
        targets
            .filter(|to| !inside(to, from) && !inside(from, to))
            .collect()
    }

    /// The modules from which the way leads back to themselves.
    fn in_circles(&self) -> Vec<&str> {
        let uses: BTreeMap<&str, BTreeSet<String>> = self
            .modules
            .keys()
            .map(|m| (m.as_str(), self.uses(m)))
            .collect();
        let returns = |start: &&str| {
            let mut seen = BTreeSet::new();
            let mut waiting: Vec<&String> = uses[start].iter().collect();
            while let Some(next) = waiting.pop() {
                if seen.insert(next.as_str()) {
                    waiting.extend(&uses[next.as_str()]);
                }
            }
            seen.contains(start)
        };
        uses.keys().copied().filter(returns).collect()
    }
}

fn circles(sources: &[Source]) -> Vec<String> {
    let mut crates: BTreeMap<&str, Vec<&Source>> = BTreeMap::new();
    for source in sources
        .iter()
        .filter(|s| s.path.contains("/src/") && !s.is_test())
    {
        crates.entry(source.home()).or_default().push(source);
    }
    let mut found = Vec::new();
    for (home, files) in crates {
        let circle = Crate::new(&files).in_circles().join(", ");
        if !circle.is_empty() {
            found.push(format!("{home}: {circle}"));
        }
    }
    found
}

#[test]
fn modules_do_not_use_each_other_in_a_circle() {
    assert_eq!(circles(&sources(&["rs"], 30)), Vec::<String>::new());
}

#[test]
fn a_circle_is_seen_however_it_is_written() {
    let with = |last: &str| {
        circles(&[
            Source::new(
                "a/src/lib.rs",
                "mod one; mod two; mod three; pub use three::Three;",
            ),
            Source::new("a/src/one.rs", "use crate::two::Two;"),
            Source::new("a/src/two.rs", "fn f() { crate::Three::new() }"),
            Source::new("a/src/three.rs", last),
            Source::new("a/src/three/part.rs", "use super::Three;"),
        ])
    };
    let nothing: [&str; 0] = [];
    assert_eq!(with("mod part; use crate::three::part::P;"), nothing);
    assert_eq!(
        with("#[cfg(test)] mod tests { use crate::one::One; }"),
        nothing
    );
    for last in [
        "use super::one;",
        "fn f() { crate::one::go() }",
        "use crate::{one::*, x};",
    ] {
        assert_eq!(with(last), ["a: one, three, two"], "{last}");
    }
}
