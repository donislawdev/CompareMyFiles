//! The engine for the page. Only types change here, a rule of comparing never lives here.

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
#[must_use]
pub fn engine_version() -> String {
    compare_engine::VERSION.to_owned()
}
