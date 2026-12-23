//! What wears code out without breaking anything: names nobody uses, another language, characters
//! nobody can see, notes to self, and checks that quietly stopped running.

use std::collections::BTreeSet;

use guards::code::{Piece, for_tests, pieces, words};
use guards::repo::{Source, read, sources};
use syn::Item;

/// Everything a person wrote, apart from the awkward files of the tests.
fn texts() -> Vec<Source> {
    let kinds = [
        "rs", "ts", "tsx", "css", "html", "json", "toml", "yml", "md", "mjs", "js",
    ];
    let mut all = sources(&kinds, 60);
    all.retain(|s| s.path != "package-lock.json");
    all
}

fn lines(sources: &[Source], wrong: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources {
        for (line, text) in source.text.lines().enumerate() {
            let problem = wrong(text);
            found.extend(problem.map(|what| format!("{}:{}: {what}", source.path, line + 1)));
        }
    }
    found
}

// Characters

/// A translation is written in its own letters.
fn is_translation(path: &str) -> bool {
    path.starts_with("apps/ui/src/texts/") && path.ends_with(".json") && !path.ends_with("/en.json")
}

/// Plain ASCII everywhere else. That one rule keeps out spaces that only look like spaces, marks
/// that turn the direction of a line, curly quotation marks, long dashes and letters of another
/// alphabet. Code that needs such a character writes its number, which a reader can see.
fn strange_characters(sources: &[Source]) -> Vec<String> {
    let plain: Vec<Source> = sources
        .iter()
        .filter(|s| !is_translation(&s.path))
        .map(|s| Source::new(&s.path, &s.text))
        .collect();
    lines(&plain, |line| {
        let strange = line.chars().find(|c| !c.is_ascii() && *c != '\u{A9}');
        strange.map(|c| format!("U+{:04X}", u32::from(c)))
    })
}

#[test]
fn every_character_can_be_seen() {
    assert_eq!(strange_characters(&texts()), Vec::<String>::new());
    let planted = [
        Source::new("a.rs", "let ok = '\\u{A0}';\nlet hidden = '\u{A0}';"),
        Source::new("b.md", "Copyright \u{A9} 2026, a \u{2013} b"),
        Source::new("apps/ui/src/texts/pl.json", "\u{17C}"),
    ];
    assert_eq!(
        strange_characters(&planted),
        ["a.rs:2: U+00A0", "b.md:1: U+2013"]
    );
}

// Language

/// Polish words written without Polish letters, which the rule about characters cannot see. Each
/// one means nothing in English. A word met in the code later is added here.
const POLISH: [&str; 40] = [
    "albo", "arkusz", "blad", "bledy", "brak", "czy", "dla", "drugi", "dziala", "jesli", "jest",
    "klucz", "klucze", "kolumna", "kolumny", "ktora", "ktory", "liczba", "nazwa", "nazwy", "nie",
    "odczyt", "oraz", "pierwszy", "plik", "pliki", "pliku", "porownaj", "roznica", "roznice",
    "teraz", "trzeba", "tylko", "wartosc", "wiersz", "wiersze", "wierszy", "wynik", "zapis",
    "zeby",
];

/// Files with Polish words on purpose.
const WITH_POLISH: [(&str, &str); 3] = [
    ("_typos.toml", "lets the words of the next one through"),
    (
        "apps/ui/test/texts.test.tsx",
        "tests plural forms on a language with three of them",
    ),
    ("crates/guards/tests/hygiene.rs", "this list"),
];

/// The words of a line, also those glued into a name: `rowCount`, `row_count`.
fn split(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut before = ' ';
    for c in line.chars() {
        if !c.is_alphabetic() || c.is_uppercase() && before.is_lowercase() {
            all.push(String::new());
        }
        if c.is_alphabetic() {
            all.last_mut()
                .expect("one is always there")
                .extend(c.to_lowercase());
        }
        before = c;
    }
    all
}

fn polish(sources: &[Source]) -> Vec<String> {
    lines(sources, |line| {
        split(line)
            .into_iter()
            .find(|word| POLISH.contains(&word.as_str()))
    })
}

#[test]
fn everything_is_in_english() {
    let mut all = texts();
    all.retain(|s| !is_translation(&s.path));
    let (known, rest): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|s| WITH_POLISH.iter().any(|(path, _)| *path == s.path));
    assert_eq!(polish(&rest), Vec::<String>::new());
    let still = known
        .iter()
        .filter(|s| !polish(std::slice::from_ref(s)).is_empty())
        .count();
    assert_eq!(
        still,
        WITH_POLISH.len(),
        "a file on the list has no Polish words any more"
    );
    let planted = Source::new(
        "a.rs",
        "// Unie is a town\nlet nazwaPliku = 1;\nfn liczba_rows() {}\n// to nie dziala",
    );
    assert_eq!(
        polish(&[planted]),
        ["a.rs:2: nazwa", "a.rs:3: liczba", "a.rs:4: nie"]
    );
}

// Notes to self

fn notes_to_self(sources: &[Source]) -> Vec<String> {
    let marks = ["TODO", "FIXME", "HACK", "XXX"];
    lines(sources, |line| {
        let word = line
            .split(|c: char| !c.is_alphanumeric())
            .find(|word| marks.contains(word));
        word.map(ToOwned::to_owned)
    })
}

#[test]
fn nothing_is_left_for_later_in_a_comment() {
    let mut all = texts();
    all.retain(|s| !s.path.ends_with("tests/hygiene.rs"));
    assert_eq!(notes_to_self(&all), Vec::<String>::new());
    let planted = Source::new("a.rs", "// TODO: more\n// a todo list\n// HACKED");
    assert_eq!(notes_to_self(&[planted]), ["a.rs:1: TODO"]);
}

// Code nobody uses

/// Public code that only the tests use, each with the reason why it stays.
const KEPT: [(&str, &str); 1] = [(
    "line",
    "the list of differences will name the line of a row, and the reader is already tested on it",
)];

/// The compiler names private code that nobody uses and says nothing about public code. Here
/// life starts at what is called from outside and spreads to what that uses. Two functions that
/// only call each other are dead, and so is one that only its tests call.
///
/// Names are compared without their types, so a dead method called like a living one is missed.
/// A guard that never accuses living code is worth that.
fn unused(pieces: &[Piece]) -> Vec<String> {
    let mut alive = vec![false; pieces.len()];
    let mut named = BTreeSet::new();
    let mut reached = BTreeSet::new();
    loop {
        let lives = |piece: &Piece| {
            // A method is only used behind a dot or a path. A variable may have the same name.
            let known = if piece.method_of.is_some() {
                &reached
            } else {
                &named
            };
            piece.called_by_others || known.contains(&piece.name)
        };
        let fresh: Vec<usize> = (0..pieces.len())
            .filter(|&i| !alive[i] && lives(&pieces[i]))
            .collect();
        if fresh.is_empty() {
            break;
        }
        for i in fresh {
            alive[i] = true;
            for word in words(&pieces[i].tokens)
                .into_iter()
                .filter(|w| w.text != pieces[i].name)
            {
                if word.reached {
                    reached.insert(word.text.clone());
                }
                named.insert(word.text);
            }
        }
    }
    let dead = pieces
        .iter()
        .zip(alive)
        .filter(|(piece, alive)| !alive && piece.public);
    dead.map(|(piece, _)| format!("{} {}", piece.place, piece.name))
        .collect()
}

fn shipped_pieces() -> Vec<Piece> {
    let mut rust = sources(&["rs"], 30);
    rust.retain(|s| {
        s.path.contains("/src/") && !s.is_test() && !s.path.starts_with("crates/guards/")
    });
    rust.iter().flat_map(pieces).collect()
}

#[test]
fn no_public_code_is_unused() {
    let all = shipped_pieces();
    assert!(
        all.iter().filter(|p| p.public).count() >= 60,
        "the scan is blind"
    );
    let dead = unused(&all);
    let kept = |place: &String| {
        KEPT.iter()
            .any(|(name, _)| place.ends_with(&format!(" {name}")))
    };
    assert_eq!(
        dead.iter().filter(|d| !kept(d)).collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
    for (name, why) in KEPT {
        assert!(
            dead.iter().any(|d| d.ends_with(&format!(" {name}"))),
            "{name} is used now ({why})"
        );
    }
}

#[test]
fn the_search_for_unused_code_follows_every_chain() {
    let text = "fn main() { let lonely = A::new().used(); chain() }\n\
                fn chain() { last() }\n\
                pub fn last() {}\n\
                pub fn round() { back() }\n\
                pub fn back() { round() }\n\
                pub struct A { unread: u8 }\n\
                impl A { pub fn new() -> A {} pub fn used(&self) { self.unread }\n\
                pub fn lonely(&self) { self.lonely() } }\n\
                pub use b::Passed;\npub struct Passed;\n\
                #[cfg(test)]\nmod tests { fn t() { super::back() } }";
    let dead = unused(&pieces(&Source::new("a.rs", text)));
    assert_eq!(
        dead,
        [
            "a.rs:4 round",
            "a.rs:5 back",
            "a.rs:8 lonely",
            "a.rs:10 Passed"
        ]
    );
}

/// The guards know a file with tests by its name, so it has to have the right one.
#[test]
fn a_file_with_only_tests_is_called_tests() {
    let wrong = |source: &Source| {
        let file = syn::parse_file(&source.text).expect("Rust");
        let named_wrong = |item: &Item| match item {
            Item::Mod(m) => m.content.is_none() && for_tests(&m.attrs) && m.ident != "tests",
            _ => false,
        };
        file.items
            .iter()
            .any(named_wrong)
            .then(|| source.path.clone())
    };
    assert_eq!(
        sources(&["rs"], 30)
            .iter()
            .filter_map(wrong)
            .collect::<Vec<_>>(),
        Vec::<String>::new()
    );
    assert!(wrong(&Source::new("a.rs", "#[cfg(test)]\nmod helpers;")).is_some());
    assert!(
        wrong(&Source::new(
            "a.rs",
            "#[cfg(test)]\nmod tests;\nmod helpers;"
        ))
        .is_none()
    );
}

// Checks

/// The commands that make the rules above and the ones of the tools more than a wish.
const CHECKS: [&str; 9] = [
    "cargo fmt --all --check",
    "cargo clippy --locked --workspace --all-targets -- -D warnings",
    "cargo test --locked --workspace",
    "npm run check",
    "check licenses bans sources",
    "bin/actionlint",
    "bin/zizmor",
    "bin/typos",
    "os: [ubuntu-24.04, windows-latest, macos-latest]",
];

fn checks_missing(workflow: &str) -> Vec<&'static str> {
    let code: Vec<&str> = workflow
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    CHECKS
        .into_iter()
        .filter(|check| !code.iter().any(|line| line.contains(check)))
        .collect()
}

#[test]
fn every_check_still_runs() {
    let workflow = read(".github/workflows/ci.yml");
    assert_eq!(checks_missing(&workflow), Vec::<&str>::new());
    let off = workflow.replace("- run: cargo fmt", "# - run: cargo fmt");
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
