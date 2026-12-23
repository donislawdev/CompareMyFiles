//! Which crate may use which, checked on what cargo itself reports.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Each of our crates with the crates of ours it may use. A new crate has to be added here,
/// which is the moment to decide where it belongs.
const ALLOWED: &[(&str, &[&str])] = &[
    ("compare-core", &[]),
    ("compare-formats", &["compare-core"]),
    ("compare-report", &["compare-core"]),
    (
        "compare-engine",
        &["compare-core", "compare-formats", "compare-report"],
    ),
    ("compare-my-files", &["compare-engine"]),
    ("compare-desktop", &["compare-engine"]),
    ("compare-web", &["compare-engine"]),
    ("build-web", &[]),
    ("guards", &[]),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn packages() -> Vec<Value> {
    let answer = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--locked", "--format-version", "1"])
        .current_dir(root())
        .output()
        .expect("cargo runs");
    assert!(
        answer.status.success(),
        "{}",
        String::from_utf8_lossy(&answer.stderr)
    );
    let all: Value = serde_json::from_slice(&answer.stdout).expect("cargo metadata is JSON");
    all["packages"]
        .as_array()
        .expect("a list of packages")
        .clone()
}

fn problems(packages: &[Value]) -> Vec<String> {
    let name = |p: &Value| p["name"].as_str().unwrap_or_default().to_owned();
    let ours: Vec<String> = packages.iter().map(name).collect();
    let mut found = Vec::new();
    for package in packages {
        let user = name(package);
        let Some((_, allowed)) = ALLOWED.iter().find(|(n, _)| *n == user) else {
            found.push(format!("{user} has no place in the layers"));
            continue;
        };
        for used in package["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .map(name)
        {
            if ours.contains(&used) && !allowed.contains(&used.as_str()) {
                found.push(format!("{user} must not use {used}"));
            }
        }
    }
    found
}

#[test]
fn every_crate_uses_only_the_layers_below_it() {
    let real = packages();
    assert_eq!(
        real.len(),
        ALLOWED.len(),
        "a crate is missing from the list or from the workspace"
    );
    assert_eq!(problems(&real), Vec::<String>::new());
}

#[test]
fn the_check_sees_a_wrong_direction_and_an_unknown_crate() {
    let mut broken = packages();
    let core = broken
        .iter_mut()
        .find(|p| p["name"] == "compare-core")
        .expect("the core");
    core["dependencies"] = serde_json::json!([{ "name": "compare-engine" }]);
    broken.push(serde_json::json!({ "name": "stray", "dependencies": [] }));
    assert_eq!(
        problems(&broken),
        [
            "compare-core must not use compare-engine",
            "stray has no place in the layers"
        ]
    );
}

#[test]
fn every_crate_follows_the_lints_of_the_workspace() {
    for package in packages() {
        let manifest = package["manifest_path"].as_str().expect("a path");
        let text = std::fs::read_to_string(manifest).expect("a manifest");
        assert!(
            text.contains("[lints]\nworkspace = true"),
            "{manifest} does not opt in"
        );
    }
}

#[test]
fn the_core_cannot_reach_files_the_console_or_the_clock() {
    let core = std::fs::read_to_string(root().join("crates/core/src/lib.rs")).expect("the core");
    assert!(core.contains("\n#![no_std]\n"), "the core lost its no_std");
    assert!(
        !core.contains("extern crate std"),
        "the core brought std back"
    );
}
