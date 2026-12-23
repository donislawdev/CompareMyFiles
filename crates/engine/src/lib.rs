//! The contract the window, the page and the command line talk to.
//!
//! The engine puts the steps together, reports progress and can be stopped. It knows
//! neither a screen nor an argument, and it returns codes and numbers, never sentences.

/// The version of the program, the same in the window, on the page and in the console.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
