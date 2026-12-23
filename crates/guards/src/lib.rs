//! What the tests in `tests/` share: which files are public, and what the Rust code in them says.
//!
//! The code is read by a real parser. A scan of lines takes a brace in a text for a brace of the
//! code sooner or later, and then a guard is quietly blind.
#![expect(
    clippy::panic,
    reason = "only tests use this, and a guard that cannot read a file has to stop"
)]

pub mod code;
pub mod repo;
