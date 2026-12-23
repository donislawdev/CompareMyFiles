//! The picture GitHub shows for the repository may only say what the program says.

use std::path::{Path, PathBuf};
use std::process::Command;

fn preview(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/social-preview")
        .join(name)
}

/// The text of one `<pre>` on the drawing, without its marks.
fn drawn(page: &str, id: &str) -> String {
    let start = format!("<pre id=\"{id}\">");
    let (_, rest) = page.split_once(&start).expect("the text is on the drawing");
    let (text, _) = rest.split_once("</pre>").expect("it ends");
    text.replace("<mark>", "").replace("</mark>", "")
}

#[test]
fn the_social_preview_shows_a_real_answer() {
    let page = std::fs::read_to_string(preview("social-preview.html")).expect("the drawing");
    let files = ["prices-may.csv", "prices-june.csv"];
    let said = Command::new(env!("CARGO_BIN_EXE_compare-my-files"))
        .args(files)
        .args(["--key", "SKU"])
        .current_dir(preview(""))
        .output()
        .expect("it starts");
    let said = String::from_utf8(said.stdout).expect("UTF-8");
    let hint = "change the drawing, draw the picture again and upload it";
    assert_eq!(drawn(&page, "says"), said.trim_end(), "{hint}");
    for (file, id) in files.into_iter().zip(["first", "second"]) {
        let file = std::fs::read_to_string(preview(file)).expect("an example file");
        assert_eq!(drawn(&page, id), file.trim_end(), "{hint}");
    }
}
