//! Checks that quietly stopped running, and versions nobody watches.

use guards::repo::{Source, read, sources};

/// The commands that make the rules of the other guards and of the tools more than a wish.
const CHECKS: [&str; 15] = [
    "cargo fmt --all --check",
    "cargo clippy --locked --workspace --all-targets -- -D warnings",
    "cargo test --locked --workspace",
    "npm run check",
    "check licenses bans sources",
    "check advisories",
    "run.sh actionlint",
    "run.sh semgrep $SCAN .",
    "run.sh osv-scanner $SCAN",
    "actions/dependency-review-action@",
    "bin/zizmor",
    "bin/typos",
    // Without the brackets the weekly run would get no systems at all: `&&` goes before `||`.
    "fromJSON((github.event_name == 'schedule' || github.event_name == 'workflow_dispatch')",
    r#"&& '["ubuntu-24.04", "windows-latest", "macos-latest"]'"#,
    r#"|| '["ubuntu-24.04", "windows-latest"]'"#,
];

/// Everything the workflows do, without what their comments say.
fn workflows() -> String {
    let mut all = String::new();
    for name in ["ci", "security", "vulnerabilities"] {
        all += &read(&format!(".github/workflows/{name}.yml"));
    }
    without_comments(&all)
}

fn without_comments(yaml: &str) -> String {
    let code = yaml.lines().filter(|l| !l.trim_start().starts_with('#'));
    code.collect::<Vec<_>>().join("\n")
}

fn checks_missing(workflows: &str) -> Vec<&'static str> {
    let missing = |check: &&str| !workflows.contains(*check);
    CHECKS.into_iter().filter(missing).collect()
}

#[test]
fn every_check_still_runs() {
    let all = workflows();
    assert_eq!(checks_missing(&all), Vec::<&str>::new());
    let off = without_comments(&all.replace("- run: cargo fmt", "# - run: cargo fmt"));
    assert_eq!(checks_missing(&off), ["cargo fmt --all --check"]);
    let cargo: toml::Table = toml::from_str(&read("Cargo.toml")).expect("TOML");
    for lint in ["unwrap_used", "panic", "exit"] {
        let level = &cargo["workspace"]["lints"]["clippy"][lint];
        assert_eq!(
            level.as_str(),
            Some("warn"),
            "a program may stop on an error: {lint}"
        );
    }
    let scripts: serde_json::Value = serde_json::from_str(&read("package.json")).expect("JSON");
    let check = scripts["scripts"]["check"].as_str().expect("a script");
    for part in ["format:check", "lint", "types", "npm test"] {
        assert!(check.contains(part), "`npm run check` lost {part}");
    }
}

// Versions of what others wrote

/// The part of Dependabot that proposes new versions for a file, and whether the file is a list
/// of packages to ask about vulnerabilities.
fn watcher(name: &str) -> Option<(&'static str, bool)> {
    match name {
        "Cargo.lock" => Some(("cargo", true)),
        "package-lock.json" => Some(("npm", true)),
        "rust-toolchain.toml" => Some(("rust-toolchain", false)),
        _ if name.ends_with("requirements.txt") => Some(("pip", true)),
        _ => None,
    }
}

/// What is wrong with how the file is watched. Nothing, when it names no versions.
fn unwatched(file: &Source, dependabot: &str, scan: &str) -> Vec<String> {
    let path = &file.path;
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let Some((tool, packages)) = watcher(name) else {
        return Vec::new();
    };
    let mut wrong = Vec::new();
    let entry = format!("package-ecosystem: {tool}\n    directory: /{folder}\n");
    if !dependabot.contains(&entry) {
        wrong.push(format!(
            "{path}: dependabot.yml has no {tool} for /{folder}"
        ));
    }
    let asked = |line: &str| {
        let file = line.trim().strip_prefix("--lockfile ");
        file.is_some_and(|f| f.rsplit(':').next() == Some(path))
    };
    if packages && !scan.lines().any(asked) {
        wrong.push(format!("{path}: vulnerabilities.yml does not ask about it"));
    }
    if packages && !scan.contains(&format!("      - {path}\n")) {
        wrong.push(format!(
            "{path}: a change to it does not start vulnerabilities.yml"
        ));
    }
    // Its seventy packages raise an alert every few days, and none of them reaches a user.
    if packages && file.text.lines().any(|l| l.starts_with("semgrep==")) {
        wrong.push(format!("{path}: Semgrep runs from ci/scanners/Dockerfile"));
    }
    wrong
}

#[test]
fn every_version_is_watched() {
    let dependabot = read(".github/dependabot.yml");
    let scan = read(".github/workflows/vulnerabilities.yml");
    let files = sources(&["lock", "json", "toml", "txt"], 10);
    let named = files.iter().filter(|f| {
        let name = f.path.rsplit('/').next();
        name.is_some_and(|name| watcher(name).is_some())
    });
    assert_eq!(named.count(), 4, "a new list of versions, or a lost one");
    let wrong: Vec<String> = files
        .iter()
        .flat_map(|f| unwatched(f, &dependabot, &scan))
        .collect();
    assert_eq!(wrong, Vec::<String>::new());

    let new = Source::new("fuzz/Cargo.lock", "version = 4\n");
    assert_eq!(unwatched(&new, &dependabot, &scan).len(), 3);
    let semgrep = Source::new("ci/lint-requirements.txt", "semgrep==1.189.0 \\\n");
    assert_eq!(
        unwatched(&semgrep, &dependabot, &scan),
        ["ci/lint-requirements.txt: Semgrep runs from ci/scanners/Dockerfile"]
    );
}

#[test]
fn every_scanner_is_held_to_its_digest_and_used() {
    let dependabot = read(".github/dependabot.yml");
    assert!(dependabot.contains("package-ecosystem: docker\n    directory: /ci/scanners\n"));
    let images = read("ci/scanners/Dockerfile");
    let images: Vec<&str> = images.lines().filter(|l| l.starts_with("FROM ")).collect();
    assert_eq!(images.len(), 3);
    let all = workflows();
    for image in images {
        let (from, name) = image.split_once(" AS ").expect("a name");
        assert!(from.contains("@sha256:"), "{name} can change by itself");
        assert!(
            all.contains(&format!("run.sh {name} ")),
            "nothing runs {name}"
        );
    }
}
