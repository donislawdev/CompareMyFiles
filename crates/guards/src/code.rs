//! Rust code as its parser sees it: items without the tests, and the words in them.

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Attribute, ImplItem, Item, Meta, Visibility};

use crate::repo::Source;

/// A piece of shipped code that has one name: a function, a method, a type or a constant.
pub struct Piece {
    pub name: String,
    pub place: String,
    /// The type it is a method of.
    pub method_of: Option<String>,
    pub public: bool,
    /// Called from outside Rust or by the language itself, so nobody has to name it.
    pub called_by_others: bool,
    pub tokens: TokenStream,
}

/// The items of a file without everything compiled for the tests only.
///
/// # Panics
/// When the file is not Rust, because then there is nothing to check.
#[must_use]
pub fn shipped(source: &Source) -> Vec<Item> {
    let file = syn::parse_file(&source.text).unwrap_or_else(|e| panic!("{}: {e}", source.path));
    without_tests(file.items)
}

fn without_tests(items: Vec<Item>) -> Vec<Item> {
    let mut left = Vec::new();
    for item in items {
        match item {
            Item::Mod(module) if for_tests(&module.attrs) => {}
            Item::Mod(module) => {
                let inside = module.content.map(|(_, items)| items).unwrap_or_default();
                left.extend(without_tests(inside));
            }
            Item::Fn(function) if for_tests(&function.attrs) => {}
            other => left.push(other),
        }
    }
    left
}

#[must_use]
pub fn for_tests(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|a| match &a.meta {
        Meta::List(list) => list.path.is_ident("cfg") && list.tokens.to_string() == "test",
        _ => a.path().is_ident("test"),
    })
}

/// Every named piece of the shipped code of a file. What `use` brings in is not a piece and
/// not a use either: a name only passed on is still used by nobody.
#[must_use]
pub fn pieces(source: &Source) -> Vec<Piece> {
    let mut found = Vec::new();
    for item in shipped(source) {
        let line = item.span().start().line;
        let place = |line: usize| format!("{}:{line}", source.path);
        let mut add = |name: String, public: bool, others: bool, tokens: TokenStream| {
            found.push(Piece {
                name,
                place: place(line),
                method_of: None,
                public,
                called_by_others: others,
                tokens,
            });
        };
        let tokens = item.to_token_stream();
        match item {
            Item::Use(_) => {}
            Item::Fn(f) => {
                let name = f.sig.ident.to_string();
                let others = name == "main" || !f.attrs.iter().all(is_plain);
                add(name, is_public(&f.vis), others, tokens);
            }
            Item::Struct(s) => add(s.ident.to_string(), is_public(&s.vis), false, tokens),
            Item::Enum(e) => add(e.ident.to_string(), is_public(&e.vis), false, tokens),
            Item::Const(c) => add(c.ident.to_string(), is_public(&c.vis), false, tokens),
            Item::Static(s) => add(s.ident.to_string(), is_public(&s.vis), false, tokens),
            Item::Type(t) => add(t.ident.to_string(), is_public(&t.vis), false, tokens),
            Item::Trait(t) => add(t.ident.to_string(), is_public(&t.vis), false, tokens),
            Item::Impl(block) if block.trait_.is_none() => {
                let of = type_name(&block.self_ty);
                for item in block.items {
                    let line = item.span().start().line;
                    let tokens = item.to_token_stream();
                    let ImplItem::Fn(method) = item else { continue };
                    found.push(Piece {
                        name: method.sig.ident.to_string(),
                        place: place(line),
                        method_of: Some(of.clone()),
                        public: is_public(&method.vis),
                        called_by_others: false,
                        tokens,
                    });
                }
            }
            // The language calls the methods of a trait, and a macro may make anything.
            _ => add(String::new(), false, true, tokens),
        }
    }
    found
}

/// An attribute that does not hand the function to somebody else, as `#[tauri::command]` does.
fn is_plain(attribute: &Attribute) -> bool {
    ["doc", "must_use", "inline", "cfg", "allow", "expect"]
        .iter()
        .any(|name| attribute.path().is_ident(name))
}

const fn is_public(visibility: &Visibility) -> bool {
    !matches!(visibility, Visibility::Inherited)
}

/// The name of a type without its parameters.
#[must_use]
pub fn type_name(of: &syn::Type) -> String {
    match of {
        syn::Type::Path(path) => path
            .path
            .segments
            .last()
            .map_or(String::new(), |last| last.ident.to_string()),
        other => other.to_token_stream().to_string(),
    }
}

/// A word of the code. Texts and comments have none. The `*` of `a::*` counts as one.
#[derive(Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    /// Reached as `a::word` or called as `.word()`, and not a variable or a field.
    pub reached: bool,
    /// The words of the path in front of it: `["std", "fs"]` for `write` in `std::fs::write`,
    /// also when it is written as `std::fs::{read, write}`.
    pub path: Vec<String>,
    /// What stands after `as`, so from here on it has another name.
    pub new_name: Option<String>,
    /// Stands in a `use`.
    pub imported: bool,
}

#[must_use]
pub fn words(tokens: &TokenStream) -> Vec<Word> {
    let mut found = Vec::new();
    collect(tokens, &[], false, &mut found);
    found
}

fn collect(tokens: &TokenStream, outer: &[String], in_use: bool, found: &mut Vec<Word>) {
    let all: Vec<TokenTree> = tokens.clone().into_iter().collect();
    let sign = |at: Option<usize>| match all.get(at?) {
        Some(TokenTree::Punct(sign)) => Some(sign.as_char()),
        _ => None,
    };
    let is_as = |at: Option<usize>| matches!(at.and_then(|at| all.get(at)), Some(TokenTree::Ident(word)) if word == "as");
    let mut path = outer.to_vec();
    let mut imported = in_use;
    for (at, token) in all.iter().enumerate() {
        let before = sign(at.checked_sub(1));
        let after_path = before == Some(':') && sign(at.checked_sub(2)) == Some(':');
        let starts_anew =
            !after_path && !matches!(token, TokenTree::Punct(p) if p.as_char() == ':');
        if starts_anew {
            // The new name in `a::{b as c}` is not inside `a`.
            let new_name = is_as(Some(at)) || is_as(at.checked_sub(1));
            path = if new_name { Vec::new() } else { outer.to_vec() };
        }
        match token {
            TokenTree::Ident(word) => {
                imported |= word == "use";
                let next = all.get(at + 1);
                let called = before == Some('.')
                    && (sign(Some(at + 1)) == Some(':')
                        || matches!(next, Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis));
                found.push(Word {
                    text: word.to_string(),
                    reached: called || !path.is_empty(),
                    path: path.clone(),
                    new_name: is_as(Some(at + 1))
                        .then(|| all.get(at + 2).map(ToString::to_string))
                        .flatten(),
                    imported,
                });
                path.push(word.to_string());
            }
            TokenTree::Punct(star) if star.as_char() == '*' && !path.is_empty() => {
                found.push(Word {
                    text: "*".into(),
                    reached: true,
                    path: path.clone(),
                    new_name: None,
                    imported,
                });
            }
            TokenTree::Punct(end) if end.as_char() == ';' => imported = false,
            // `a::{b, c}` keeps the path, and any other bracket starts anew.
            TokenTree::Group(group) if after_path && group.delimiter() == Delimiter::Brace => {
                collect(&group.stream(), &path, imported, found);
            }
            TokenTree::Group(group) => collect(&group.stream(), &[], false, found),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Piece> {
        pieces(&Source::new("x.rs", text))
    }

    #[test]
    fn pieces_leave_the_tests_out() {
        let found = read(
            "use a::b;\npub fn one() {}\n#[cfg(test)]\nmod tests { pub fn no() {} }\n\
             impl<T> Big<T> {\n pub fn two(&self) {}\n}\nimpl Drop for Big { fn drop(&mut self) {} }\n\
             mod inner { #[tauri::command] fn three() {} }\n#[cfg(test)]\nfn helper() {}",
        );
        let shown: Vec<_> = found
            .iter()
            .map(|p| {
                (
                    p.name.as_str(),
                    p.place.as_str(),
                    p.public,
                    p.called_by_others,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("one", "x.rs:2", true, false),
                ("two", "x.rs:6", true, false),
                ("", "x.rs:8", false, true),
                ("three", "x.rs:9", false, true),
            ]
        );
        assert_eq!(found[1].method_of.as_deref(), Some("Big"));
    }

    #[test]
    fn words_know_the_path_they_stand_behind() {
        let of = |code: &str| words(&code.parse().expect("tokens"));
        let shown = |code: &str| {
            let show = |w: Word| [w.path, vec![w.text]].concat().join("/");
            of(code).into_iter().map(show).collect::<Vec<_>>().join(" ")
        };
        for (code, found) in [
            ("a::b::c", "a a/b a/b/c"),
            ("a::{b::{self, c}, d}; e", "a a/b a/b/self a/b/c a/d e"),
            ("a::{b as c, d}", "a a/b as c a/d"),
            ("a::*; b::{c, *}; d * e; f(*g)", "a a/* b b/c b/* d e f g"),
            ("a::B { c: d } ; m!(e::f)", "a a/B c d m e e/f"),
            ("f(\"a::b\") // c::d", "f"),
        ] {
            assert_eq!(shown(code), found, "{code}");
        }
        let reached = of("x.len() + y.len + z.into::<u8>() + len");
        let reached: Vec<_> = reached
            .iter()
            .filter(|w| w.reached)
            .map(|w| w.text.as_str())
            .collect();
        assert_eq!(reached, ["len", "into"]);
        let renamed: Vec<_> = of("use a::b as c;")
            .into_iter()
            .filter_map(|w| Some((w.text, w.new_name?)))
            .collect();
        assert_eq!(renamed, [("b".to_owned(), "c".to_owned())]);
        let imported = of("use a::{b, c::{d}}; e(f); { use g::*; h }");
        let imported = imported.iter().filter(|w| w.imported && w.text != "use");
        assert_eq!(
            imported.map(|w| w.text.as_str()).collect::<String>(),
            "abcdg*"
        );
    }
}
