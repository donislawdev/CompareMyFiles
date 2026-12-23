//! What the programs may touch outside themselves.
//!
//! Two promises stand on this: files are never sent anywhere, and a compared file is never
//! changed. Nothing is allowed here that is not written down, so a new way out is a decision and
//! not an accident.
//!
//! This reads our own source. What libraries do is held by `deny.toml`, the built program is
//! looked at in `apps/cli/tests/imports.rs`, and the window in `window.rs`.

use std::collections::BTreeSet;

use guards::code::{shipped, words};
use guards::repo::{Source, read, sources};
use quote::ToTokens;

/// Modules of the standard library that lead out of the program.
const WAYS_OUT: [&str; 7] = ["env", "fs", "net", "os", "process", "thread", "time"];

/// What is used of them, file by file, and why it is harmless. A file or a name that is not here
/// is refused, and so is a line that is no longer needed.
const ALLOWED: [(&str, &str, &str); 5] = [
    (
        "apps/cli/src/compare.rs",
        "fs::read",
        "loads a file to compare, and cannot change it",
    ),
    (
        "apps/cli/src/compare.rs",
        "fs::canonicalize",
        "tells whether two names lead to one file",
    ),
    (
        "apps/cli/src/compare.rs",
        "thread::scope",
        "reads both files at once",
    ),
    ("apps/cli/src/main.rs", "env::args_os", "the arguments"),
    (
        "apps/cli/src/main.rs",
        "process::ExitCode",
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

/// Everything a file uses of the ways out, such as `fs::read`.
fn used(source: &Source) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for word in shipped(source)
        .iter()
        .flat_map(|item| words(&item.to_token_stream()))
    {
        let mut path = word.path;
        // `fs::{self as disk}` is about `fs`.
        if word.text != "self" {
            path.push(word.text);
        }
        let step = |at: usize| path.get(at).map(String::as_str);
        // The standard library under another name, or all of it at once, hides what comes after.
        if step(0) == Some("std") && (word.renamed && path.len() == 1 || step(1) == Some("*")) {
            found.insert("std".to_owned());
        }
        // Code the compiler does not check can call anything.
        if step(0) == Some("unsafe") {
            found.insert("unsafe".to_owned());
        }
        let Some(at) = path
            .iter()
            .position(|step| WAYS_OUT.contains(&step.as_str()))
        else {
            continue;
        };
        // `use std::fs` does nothing yet, and a plain `fs` may be a variable.
        if let Some(what) = step(at + 1) {
            found.insert(format!("{}::{what}", path[at]));
        } else if word.renamed && at > 0 {
            found.insert(format!("{} under another name", path[at]));
        }
    }
    found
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
            let known = ALLOWED
                .iter()
                .any(|(path, name, _)| *path == source.path && *name == what);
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
            "net::TcpStream",
        ),
        (
            "fn f() { std::process::Command::new(a); }",
            "process::Command",
        ),
        ("fn f() { m!(std::env::var(a)); }", "env::var"),
        ("fn f() { core::time::Duration::MAX; }", "time::Duration"),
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
