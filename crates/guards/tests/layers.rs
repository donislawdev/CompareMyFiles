//! Which crate may use which, checked on what cargo itself reports.

use std::collections::BTreeSet;
use std::process::Command;

use guards::repo::{read, root};
use serde_json::Value;

struct Place {
    name: &'static str,
    /// Crates of ours it may use.
    may_use: &'static [&'static str],
    /// Libraries it is made of, apart from those only its tests use.
    libraries: &'static [&'static str],
}

/// A new crate has to be added here, which is the moment to decide where it belongs. So has a new
/// library, which is the moment to ask what else it does, who keeps it up and whether it works on
/// the page.
const PLACES: [Place; 9] = [
    Place {
        name: "compare-core",
        may_use: &[],
        libraries: &[
            "encoding_rs",
            "foldhash",
            "hashbrown",
            "unicode-normalization",
        ],
    },
    Place {
        name: "compare-formats",
        may_use: &["compare-core"],
        libraries: &["chardetng", "encoding_rs", "flate2", "memchr", "quick-xml"],
    },
    Place {
        name: "compare-report",
        may_use: &["compare-core"],
        libraries: &[],
    },
    Place {
        name: "compare-engine",
        may_use: &["compare-core", "compare-formats", "compare-report"],
        libraries: &[],
    },
    Place {
        name: "compare-my-files",
        may_use: &["compare-engine"],
        libraries: &["ctrlc"],
    },
    Place {
        name: "compare-desktop",
        may_use: &["compare-engine"],
        libraries: &["tauri", "tauri-build"],
    },
    Place {
        name: "compare-web",
        may_use: &["compare-engine"],
        libraries: &["wasm-bindgen"],
    },
    Place {
        name: "build-web",
        may_use: &[],
        libraries: &["wasm-bindgen-cli-support"],
    },
    Place {
        name: "guards",
        may_use: &[],
        libraries: &["proc-macro2", "quote", "syn"],
    },
];

/// The same for the interface.
const INTERFACE: [&str; 3] = ["@tauri-apps/api", "react", "react-dom"];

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
        let Some(place) = PLACES.iter().find(|place| place.name == user) else {
            found.push(format!("{user} has no place in the layers"));
            continue;
        };
        let mut libraries = BTreeSet::new();
        for dependency in package["dependencies"].as_array().into_iter().flatten() {
            let used = name(dependency);
            if ours.contains(&used) {
                if !place.may_use.contains(&used.as_str()) {
                    found.push(format!("{user} must not use {used}"));
                }
            } else if dependency["kind"] != "dev" {
                libraries.insert(used);
            }
        }
        if !libraries.iter().eq(place.libraries) {
            let written = place.libraries;
            found.push(format!(
                "{user} is made of {libraries:?} and not of {written:?}"
            ));
        }
    }
    found
}

#[test]
fn every_crate_uses_only_the_layers_below_it() {
    let real = packages();
    assert_eq!(
        real.len(),
        PLACES.len(),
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
    core["dependencies"] = serde_json::json!([
        { "name": "compare-engine", "kind": null },
        { "name": "left-pad", "kind": null },
        { "name": "proptest", "kind": "dev" },
    ]);
    broken.push(serde_json::json!({ "name": "stray", "dependencies": [] }));
    assert_eq!(
        problems(&broken),
        [
            "compare-core must not use compare-engine",
            r#"compare-core is made of {"left-pad"} and not of ["encoding_rs", "foldhash", "hashbrown", "unicode-normalization"]"#,
            "stray has no place in the layers"
        ]
    );
}

#[test]
fn the_interface_is_made_of_known_libraries() {
    let all: Value = serde_json::from_str(&read("package.json")).expect("JSON");
    let used = all["dependencies"].as_object().expect("libraries").keys();
    assert_eq!(used.collect::<Vec<_>>(), INTERFACE);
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
