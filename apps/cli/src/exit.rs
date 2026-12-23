//! The exit codes, the same as those of `diff` where it has them. Scripts depend on them.

/// No differences, or a question about the program itself was answered.
pub const SAME: u8 = 0;
pub const DIFFERENT: u8 = 1;
/// The arguments have to be corrected.
pub const WRONG_ARGUMENTS: u8 = 2;
pub const NOT_READ: u8 = 3;
/// The result could not be written.
pub const NOT_WRITTEN: u8 = 4;
/// The program itself went wrong.
pub const OUR_MISTAKE: u8 = 5;

/// Why there is no result: what to tell and the exit code that goes with it.
pub struct Failure {
    pub code: u8,
    pub text: String,
}
