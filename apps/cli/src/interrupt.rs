//! Ctrl+C on Windows.
//!
//! Linux and macOS end a program by a signal, and every shell there calls it code 130. Windows
//! ends it with a large negative number that no script knows, so there it gets the same 130.

/// From now on Ctrl+C ends the program with 130.
#[cfg(windows)]
#[expect(
    clippy::exit,
    reason = "nothing is left half done, because files are only read and the result is written last"
)]
pub fn listen() {
    let listens = ctrlc::set_handler(|| {
        std::process::exit(i32::from(crate::exit::INTERRUPTED));
    });
    // When it fails, Windows still ends the program, only with its own number.
    debug_assert!(listens.is_ok(), "{listens:?}");
}

#[cfg(not(windows))]
pub const fn listen() {}
