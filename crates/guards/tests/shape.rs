//! The code stays in pieces a person can read, also after years.
//!
//! clippy and oxlint measure single functions, with the limits in `clippy.toml` and
//! `.oxlintrc.json`. Neither sees a file that grows by twenty lines a week, a type that
//! collects one more method each time or code that was copied. That is measured here, and
//! modules that use each other in a circle in `circles.rs`.
//!
//! A limit is never raised to let a piece of code in. The code is split instead.

use std::collections::BTreeMap;

use guards::code::{pieces, shipped};
use guards::repo::{Source, read, sources};
use syn::Item;

const LINES_IN_FILE: usize = 400;
const METHODS_OF_TYPE: usize = 15;
const FIELDS_OF_TYPE: usize = 10;
/// This many lines in a row, the same in two places, are a copy and not a coincidence.
const COPIED_LINES: usize = 10;

/// Lints about the shape of a function, each with the key of its limit in `clippy.toml`.
const CLIPPY: [(&str, &str); 7] = [
    ("too_many_lines", "too-many-lines-threshold"),
    ("cognitive_complexity", "cognitive-complexity-threshold"),
    ("excessive_nesting", "excessive-nesting-threshold"),
    ("too_many_arguments", "too-many-arguments-threshold"),
    ("type_complexity", "type-complexity-threshold"),
    ("struct_excessive_bools", "max-struct-bools"),
    ("fn_params_excessive_bools", "max-fn-params-bools"),
];
/// The same for the interface, in `.oxlintrc.json`.
const OXLINT: [&str; 6] = [
    "complexity",
    "max-depth",
    "max-lines-per-function",
    "max-nested-callbacks",
    "max-params",
    "import/no-cycle",
];

fn code() -> Vec<Source> {
    sources(&["rs", "ts", "tsx", "css", "mjs", "js"], 40)
}

// Files

fn too_long(sources: &[Source]) -> Vec<String> {
    let lines = |s: &Source| s.text.lines().count();
    let long = sources.iter().filter(|s| lines(s) > LINES_IN_FILE);
    long.map(|s| format!("{} has {} lines", s.path, lines(s)))
        .collect()
}

#[test]
fn no_file_is_too_long_to_read() {
    assert_eq!(too_long(&code()), Vec::<String>::new());
    let of = |lines| [Source::new("a.rs", &"x\n".repeat(lines))];
    assert_eq!(too_long(&of(LINES_IN_FILE)).len(), 0);
    assert_eq!(too_long(&of(LINES_IN_FILE + 1)).len(), 1);
}

// Types

fn too_big(sources: &[Source]) -> Vec<String> {
    let mut found = Vec::new();
    let mut methods: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for source in sources.iter().filter(|s| !s.is_test()) {
        // All `impl` blocks together, so splitting one of them does not hide anything.
        for of in pieces(source)
            .into_iter()
            .filter_map(|piece| piece.method_of)
        {
            *methods.entry((source.home(), of)).or_default() += 1;
        }
        for item in shipped(source) {
            if let Item::Struct(s) = item
                && s.fields.len() > FIELDS_OF_TYPE
            {
                found.push(format!(
                    "{}: {} has {} fields",
                    source.path,
                    s.ident,
                    s.fields.len()
                ));
            }
        }
    }
    let many = methods
        .into_iter()
        .filter(|(_, count)| *count > METHODS_OF_TYPE);
    found.extend(many.map(|((home, of), count)| format!("{home}: {of} has {count} methods")));
    found
}

#[test]
fn no_type_does_everything() {
    assert_eq!(too_big(&sources(&["rs"], 30)), Vec::<String>::new());
    let methods = |from: usize, to: usize| {
        let all: String = (from..to).map(|i| format!("fn m{i}() {{}}")).collect();
        format!("impl<T> Big<T> {{ {all} }}")
    };
    let fields: String = (0..=FIELDS_OF_TYPE).map(|i| format!("f{i}: u8,")).collect();
    let planted = [
        Source::new("a/src/one.rs", &methods(0, METHODS_OF_TYPE)),
        Source::new(
            "a/src/two.rs",
            &(methods(90, 91) + &format!("struct Wide {{ {fields} }}")),
        ),
    ];
    assert_eq!(too_big(&planted[..1]).len(), 0);
    assert_eq!(too_big(&planted).len(), 2);
}

// Copies

fn copies(sources: &[Source]) -> Vec<String> {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut found = Vec::new();
    for source in sources {
        let says_something = |line: &str| {
            !line.is_empty()
                && !["//", "/*", "*", "use ", "import "]
                    .iter()
                    .any(|start| line.starts_with(start))
        };
        let lines: Vec<(usize, &str)> = source
            .text
            .lines()
            .map(str::trim)
            .enumerate()
            .filter(|(_, line)| says_something(line))
            .collect();
        // Where the last copy ended, so a long one is named once.
        let mut told = 0;
        for (at, block) in lines.windows(COPIED_LINES).enumerate() {
            let place = format!("{}:{}", source.path, block[0].0 + 1);
            let text = block
                .iter()
                .map(|(_, line)| *line)
                .collect::<Vec<_>>()
                .join("\n");
            if let Some(first) = seen.get(&text) {
                if at >= told {
                    found.push(format!("{place} repeats {first}"));
                }
                told = at + COPIED_LINES;
            } else {
                seen.insert(text, place);
            }
        }
    }
    found
}

#[test]
fn nothing_is_copied_instead_of_shared() {
    assert_eq!(copies(&code()), Vec::<String>::new());
    let block = |lines: usize| {
        (0..lines)
            .map(|i| format!("  do({i});\n// why\n"))
            .collect::<String>()
    };
    let planted = |lines| {
        [
            Source::new("a.rs", &block(lines)),
            Source::new("b.ts", &format!("start\n{}", block(lines))),
        ]
    };
    assert_eq!(copies(&planted(COPIED_LINES - 1)).len(), 0);
    assert_eq!(
        copies(&planted(COPIED_LINES + 5)),
        ["b.ts:2 repeats a.rs:1"]
    );
}

// Functions: the limits are in clippy and oxlint, and this holds them in place

fn limits_missing(cargo: &str, clippy: &str, oxlint: &str) -> Vec<String> {
    let cargo: toml::Table = toml::from_str(cargo).expect("Cargo.toml is TOML");
    let clippy: toml::Table = toml::from_str(clippy).expect("clippy.toml is TOML");
    let oxlint: serde_json::Value = serde_json::from_str(oxlint).expect(".oxlintrc.json is JSON");
    let mut missing = Vec::new();
    for (lint, key) in CLIPPY {
        if cargo["workspace"]["lints"]["clippy"]
            .get(lint)
            .and_then(toml::Value::as_str)
            != Some("warn")
        {
            missing.push(lint.to_owned());
        }
        // Without a number clippy quietly takes its own, which is much higher.
        if clippy.get(key).and_then(toml::Value::as_integer).is_none() {
            missing.push(key.to_owned());
        }
    }
    let is_on =
        |rule: &serde_json::Value| rule == "error" || rule[0] == "error" && !rule[1].is_null();
    missing.extend(
        OXLINT
            .iter()
            .filter(|rule| !is_on(&oxlint["rules"][**rule]))
            .map(ToString::to_string),
    );
    missing
}

#[test]
fn every_limit_of_a_function_is_on() {
    let (cargo, clippy, oxlint) = (
        read("Cargo.toml"),
        read("clippy.toml"),
        read(".oxlintrc.json"),
    );
    assert_eq!(
        limits_missing(&cargo, &clippy, &oxlint),
        Vec::<String>::new()
    );
    let cargo = cargo.replace("too_many_lines = \"warn\"", "");
    let clippy = clippy.replace("excessive-nesting-threshold", "# ");
    let oxlint = oxlint.replace("\"max-params\": [\"error\"", "\"max-params\": [\"off\"");
    assert_eq!(
        limits_missing(&cargo, &clippy, &oxlint),
        [
            "too_many_lines",
            "excessive-nesting-threshold",
            "max-params"
        ]
    );
}

/// Both tools prefer the settings in the folder next to the code, so a second file there would
/// quietly replace the limits.
fn other_settings(sources: &[Source]) -> Vec<&str> {
    let names = [
        "clippy.toml",
        ".clippy.toml",
        ".oxlintrc.json",
        ".oxlintrc.jsonc",
        "oxlint.config.ts",
    ];
    let paths = sources.iter().map(|s| s.path.as_str());
    paths
        .filter(|path| {
            path.rsplit_once('/')
                .is_some_and(|(_, name)| names.contains(&name))
        })
        .collect()
}

#[test]
fn the_limits_are_the_same_everywhere() {
    assert_eq!(
        other_settings(&sources(&["toml", "json", "jsonc", "ts"], 15)),
        Vec::<&str>::new()
    );
    let planted = [
        "clippy.toml",
        "crates/core/clippy.toml",
        "apps/ui/.oxlintrc.json",
    ];
    let planted = planted.map(|path| Source::new(path, ""));
    assert_eq!(
        other_settings(&planted),
        ["crates/core/clippy.toml", "apps/ui/.oxlintrc.json"]
    );
}

/// Places where one function is let off a limit that holds for all the others.
fn exceptions(sources: &[Source]) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources {
        let groups = ["all", "complexity", "pedantic", "nursery"];
        let lints = CLIPPY.iter().map(|(lint, _)| *lint).chain(groups);
        let mut ways: Vec<String> = lints.map(|lint| format!("clippy::{lint}")).collect();
        if !source.is(&["rs"]) {
            ways = vec!["eslint-disable".into(), "oxlint-disable".into()];
        }
        for (line, text) in source.text.lines().enumerate() {
            let hit = ways.iter().find(|way| text.contains(*way));
            found.extend(hit.map(|way| format!("{}:{} has {way}", source.path, line + 1)));
        }
    }
    found
}

#[test]
fn no_function_is_let_off_a_limit() {
    assert_eq!(exceptions(&code()), Vec::<String>::new());
    let rust = format!("#[expect(clippy::{}, reason = \"long\")]", CLIPPY[0].0);
    let planted = [
        Source::new("a.rs", &rust),
        Source::new("b.ts", "// oxlint-disable-next-line max-depth"),
    ];
    assert_eq!(exceptions(&planted).len(), 2);
}
