//! What the window may do, read from its real settings.

use std::path::Path;

use serde_json::Value;

/// On its own, WebView2 asks an address of Microsoft for settings at every start (measured
/// on 2026-12-23). This leaves it without a way to find any address. The one exception is
/// this computer, where the interface is served from during development.
const NO_ADDRESSES: &str = r#"--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1""#;

fn read(name: &str) -> Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop")
        .join(name);
    let text = std::fs::read_to_string(file).expect("the file is there");
    serde_json::from_str(&text).expect("the file is JSON")
}

/// Every way in which these settings would let the window reach further than it may.
fn problems(settings: &Value, permissions: &Value) -> Vec<&'static str> {
    let mut found = Vec::new();
    let windows = settings["app"]["windows"].as_array();
    let flags = |w: &Value| w["additionalBrowserArgs"].as_str().unwrap_or("").to_owned();
    if !windows
        .is_some_and(|all| !all.is_empty() && all.iter().all(|w| flags(w).contains(NO_ADDRESSES)))
    {
        found.push("a window can look up addresses");
    }
    let rules = settings["app"]["security"]["csp"].as_str().unwrap_or("");
    if !rules.starts_with("default-src 'none';") || rules.contains("https:") || rules.contains('*')
    {
        found.push("the interface can load something from outside");
    }
    if permissions["permissions"]
        .as_array()
        .is_none_or(|all| !all.is_empty())
    {
        found.push("the interface got a permission of the system");
    }
    found
}

#[test]
fn the_window_reaches_nothing_but_the_engine() {
    let found = problems(&read("tauri.conf.json"), &read("capabilities/main.json"));
    assert_eq!(found, Vec::<&str>::new());
}

#[test]
fn the_check_sees_each_way_out() {
    let mut settings = read("tauri.conf.json");
    settings["app"]["windows"][0]["additionalBrowserArgs"] = Value::Null;
    settings["app"]["security"]["csp"] = "default-src 'none'; img-src https:".into();
    let permissions = serde_json::json!({ "permissions": ["core:default"] });
    assert_eq!(problems(&settings, &permissions).len(), 3);
}
