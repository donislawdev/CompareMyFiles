//! What the programs may touch outside themselves.
//!
//! Two promises stand on this: files are never sent anywhere, and a compared file is never
//! changed. Nothing is allowed here that is not written down, so a new way out is a decision and
//! not an accident.
//!
//! This reads our own source. What libraries do is held by `deny.toml`, the built program is
//! looked at in `apps/cli/tests/imports.rs`, and the window in `window.rs`.

use std::collections::{BTreeMap, BTreeSet};

use guards::code::{Word, shipped, words};
use guards::repo::{Source, read, sources};
use quote::ToTokens;

/// Modules of the standard library that lead out of the program.
const WAYS_OUT: [&str; 7] = ["env", "fs", "net", "os", "process", "thread", "time"];

/// What an open file can change about itself, also when it was opened only for reading.
const CHANGES: [&str; 4] = ["set_len", "set_modified", "set_permissions", "set_times"];

/// What is used of them, file by file, and why it is harmless. A file or a name that is not here
/// is refused, and so is a line that is no longer needed.
const ALLOWED: [(&str, &str, &str); 7] = [
    (
        "apps/cli/src/compare.rs",
        "fs::canonicalize",
        "tells whether two names lead to one file",
    ),
    (
        "apps/cli/src/interrupt.rs",
        "process::exit",
        "ends with a code scripts know after Ctrl+C",
    ),
    (
        "apps/cli/src/load.rs",
        "fs::File::open",
        "opens a file to compare, only for reading",
    ),
    (
        "apps/cli/src/load.rs",
        "fs::Metadata",
        "tells whether a file changed while it was read",
    ),
    (
        "apps/cli/src/load.rs",
        "thread::scope",
        "reads both files at once",
    ),
    ("apps/cli/src/main.rs", "env::args_os", "the arguments"),
    (
        "apps/cli/src/main.rs",
        "process::ExitCode::from",
        "the answer for scripts",
    ),
];

/// Crates that work on data in memory only, so that they do the same on the page. For them there
/// are no exceptions.
const LAYERS: [&str; 4] = [
    "crates/core/",
    "crates/engine/",
    "crates/formats/",
    "crates/report/",
];

/// Everything a file uses of the ways out, such as `fs::File::open`, also when `File` was brought
/// in by a `use` before.
fn used(source: &Source) -> BTreeSet<String> {
    let all: Vec<Word> = shipped(source)
        .iter()
        .flat_map(|item| words(&item.to_token_stream()))
        .collect();
    let mut brought: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for word in all.iter().filter(|word| word.imported) {
        let path = path_of(word);
        if way_out(&path).is_some_and(|at| at + 1 < path.len()) {
            brought.insert(&word.text, path);
        }
    }
    let mut found = BTreeSet::new();
    for word in &all {
        let mut path = path_of(word);
        if let Some(whole) = path.first().and_then(|first| brought.get(first.as_str()))
            && !word.imported
        {
            path.splice(..1, whole.iter().cloned());
        }
        found.extend(what_is_used(word, &path));
    }
    // `fs::File` says nothing more when `fs::File::open` is there.
    let whole = found.clone();
    found.retain(|what| !whole.iter().any(|longer| is_start_of(what, longer)));
    found
}

fn path_of(word: &Word) -> Vec<String> {
    let mut path = word.path.clone();
    // `fs::{self as disk}` is about `fs`.
    if word.text != "self" {
        path.push(word.text.clone());
    }
    path
}

fn way_out(path: &[String]) -> Option<usize> {
    path.iter()
        .position(|step| WAYS_OUT.contains(&step.as_str()))
}

fn is_start_of(path: &str, longer: &str) -> bool {
    longer
        .strip_prefix(path)
        .is_some_and(|rest| rest.starts_with("::"))
}

fn what_is_used(word: &Word, path: &[String]) -> Option<String> {
    let step = |at: usize| path.get(at).map(String::as_str);
    // The standard library under another name, or all of it at once, hides what comes after.
    if step(0) == Some("std")
        && (word.new_name.is_some() && path.len() == 1 || step(1) == Some("*"))
    {
        return Some("std".to_owned());
    }
    // Code the compiler does not check can call anything.
    if step(0) == Some("unsafe") {
        return Some("unsafe".to_owned());
    }
    if word.reached && CHANGES.contains(&word.text.as_str()) {
        return Some(word.text.clone());
    }
    let at = way_out(path)?;
    let what = path[at..].join("::");
    if word.new_name.is_some() && at > 0 {
        return Some(format!("{what} under another name"));
    }
    // `use std::fs` does nothing yet, and a plain `fs` may be a variable.
    (at + 1 < path.len()).then_some(what)
}

fn programs() -> Vec<Source> {
    let mut all = sources(&["rs"], 30);
    all.retain(|s| {
        let ours = s.path.starts_with("apps/") || s.path.starts_with("crates/");
        ours && s.path.contains("/src/") && !s.is_test() && s.home() != "crates/guards"
    });
    assert!(all.len() >= 15, "only {} files are left", all.len());
    all
}

fn refused(sources: &[Source]) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources {
        for what in used(source) {
            let known = ALLOWED.iter().any(|(path, name, _)| {
                *path == source.path && (*name == what || is_start_of(&what, name))
            });
            if !known {
                found.push(format!("{} uses {what}", source.path));
            }
        }
    }
    found
}

#[test]
fn the_programs_touch_only_what_is_written_down() {
    let all = programs();
    assert_eq!(refused(&all), Vec::<String>::new());
    for (path, name, why) in ALLOWED {
        assert!(
            !LAYERS.iter().any(|layer| path.starts_with(layer)),
            "{path} may not have exceptions"
        );
        let still = all.iter().any(|s| s.path == path && used(s).contains(name));
        assert!(still, "{path} no longer uses {name} ({why})");
    }
}

#[test]
fn every_way_out_is_seen() {
    for (text, found) in [
        ("fn f() { std::fs::write(a, b); }", "fs::write"),
        (
            "use std::fs; fn f() { fs::remove_file(a); }",
            "fs::remove_file",
        ),
        (
            "use std::{fs::{File, OpenOptions}, io};",
            "fs::File, fs::OpenOptions",
        ),
        (
            "use std::{fs, fs as disk}; fn f() { fs::read(a); }",
            "fs under another name, fs::read",
        ),
        ("use std::fs::{self as disk};", "fs under another name"),
        ("use std::fs::*;", "fs::*"),
        (
            "use std as s; fn f() { s::net::connect(a); }",
            "net::connect, std",
        ),
        ("use std::{self as s};", "std"),
        ("use std::*;", "std"),
        ("fn f() { crate::fs::write(a, b); }", "fs::write"),
        (
            "fn f() { let s = std::net::TcpStream::connect(a); }",
            "net::TcpStream::connect",
        ),
        (
            "use std::fs::File; fn f(a: &File) { File::create(b); a.set_permissions(c); }",
            "fs::File::create, set_permissions",
        ),
        (
            "fn f() { use std::fs::{File, self}; File::open(a); fs::File::create(b); }",
            "fs::File::create, fs::File::open",
        ),
        (
            "use std::fs::File as F; fn f() { F::create(a); }",
            "fs::File under another name",
        ),
        (
            "fn f() { std::process::Command::new(a); }",
            "process::Command::new",
        ),
        ("fn f() { m!(std::env::var(a)); }", "env::var"),
        (
            "fn f() { core::time::Duration::MAX; }",
            "time::Duration::MAX",
        ),
        ("fn f() { unsafe { connect(a) } }", "unsafe"),
        (
            "fn f() { let fs = 1; fs as u8; env!(\"std::net\"); x.time(); } // std::net::UdpSocket",
            "",
        ),
        (
            "use std::{fs, io::{self, Read}}; #[cfg(test)] mod tests { use std::net::TcpStream; }",
            "",
        ),
    ] {
        let seen: Vec<_> = used(&Source::new("a.rs", text)).into_iter().collect();
        assert_eq!(seen.join(", "), found, "{text}");
    }
}

/// Ways of a browser to send something, to keep something or to write a file.
const BROWSER: [&str; 14] = [
    "fetch",
    "XMLHttpRequest",
    "WebSocket",
    "WebTransport",
    "EventSource",
    "RTCPeerConnection",
    "sendBeacon",
    "serviceWorker",
    "localStorage",
    "sessionStorage",
    "indexedDB",
    "cookie",
    "caches",
    "showSaveFilePicker",
];

fn browser_ways(sources: &[Source]) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources {
        let words = source.text.split(|c: char| !c.is_alphanumeric());
        let mut hits: BTreeSet<&str> = words.filter(|word| BROWSER.contains(word)).collect();
        if source.text.contains("://") {
            hits.insert("an address");
        }
        found.extend(
            hits.into_iter()
                .map(|word| format!("{} has {word}", source.path)),
        );
    }
    found
}

#[test]
fn the_interface_neither_sends_nor_keeps_anything() {
    let mut all = sources(&["ts", "tsx", "css", "html"], 10);
    all.retain(|s| s.path.starts_with("apps/ui/") && !s.is_test());
    assert!(all.len() >= 8, "only {} files are left", all.len());
    assert_eq!(browser_ways(&all), Vec::<String>::new());
    let planted = Source::new("a.ts", "await window.fetch(`https://x`); prefetch");
    assert_eq!(
        browser_ways(&[planted]),
        ["a.ts has an address", "a.ts has fetch"]
    );
}

/// The browser itself refuses what these rules do not allow, also to the libraries.
#[test]
fn the_page_may_load_only_its_own_files() {
    let settings = read("apps/ui/vite.config.ts");
    let start = settings
        .find("\"default-src 'none';")
        .expect("the rules of the page");
    let end = start
        + settings[start..]
            .find("\";\n")
            .expect("the end of the rules");
    let rules = &settings[start..end];
    assert!(rules.contains("connect-src 'self'"), "{rules}");
    assert!(
        !rules.contains(':') || rules.matches(':').count() == rules.matches("data:").count(),
        "{rules}"
    );
    assert!(!rules.contains('*'), "{rules}");
}
