//! Files for the built program and what it said about them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder with these files, new for every test.
pub fn folder(test: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the last run is removed");
    }
    fs::create_dir_all(&folder).expect("a folder");
    for (name, content) in files {
        fs::write(folder.join(name), content).expect("a file");
    }
    folder
}

pub struct Said {
    pub code: i32,
    pub out: String,
    pub err: String,
}

pub fn run_in(folder: &Path, args: &[&str]) -> Said {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_compare-my-files"))
        .args(args)
        .current_dir(folder)
        .output()
        .expect("it starts");
    let text = |bytes| String::from_utf8(bytes).expect("the program writes UTF-8");
    Said {
        code: status.code().expect("it ends by itself"),
        out: text(stdout),
        err: text(stderr),
    }
}

/// Runs a comparison that has to end without a result and returns what was said.
pub fn refused(folder: &Path, code: i32, args: &[&str]) -> String {
    let said = run_in(folder, args);
    assert_eq!((said.code, said.out.as_str()), (code, ""), "{}", said.err);
    said.err
}
