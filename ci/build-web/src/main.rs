//! Builds the engine for the page and the TypeScript that calls it. Run by `npm run engine`.
//!
//! The usual way is to install the `wasm-bindgen` program, which has to be exactly the version
//! of the library. Here both come from Cargo.lock, so they cannot drift apart.

use std::error::Error;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use wasm_bindgen_cli_support::Bindgen;

const TARGET: &str = "wasm32-unknown-unknown";

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = root.join("target");
    let built = Command::new(env!("CARGO"))
        .args([
            "build",
            "--locked",
            "-p",
            "compare-web",
            "--profile",
            "web",
            "--target",
            TARGET,
        ])
        .arg("--target-dir")
        .arg(&target)
        .current_dir(&root)
        .status()?;
    if !built.success() {
        return Err("the engine did not build".into());
    }
    let out = root.join("apps/ui/src/engine/pkg");
    Bindgen::new()
        .input_path(target.join(TARGET).join("web/compare_web.wasm"))
        .web(true)?
        // Without this the generated code does not know where its .wasm file is.
        .omit_default_module_path(false)
        .typescript(true)
        .generate(&out)?;
    writeln!(std::io::stdout(), "engine for the page: {}", out.display())?;
    Ok(())
}
