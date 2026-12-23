//! Matching rows, comparing values and naming the reasons, on data already in memory.
//!
//! This crate has no `std` on purpose. The compiler then refuses a file, a console, a
//! clock or a thread here, so a result can depend only on the data and the settings.
#![no_std]

extern crate alloc;

mod cells;
mod differences;
mod ledger;
mod matching;
mod plan;
mod problem;
mod table;

pub use cells::{Cells, CellsBuilder, Column};
pub use differences::{Comparer, Differences};
pub use ledger::{Count, Ledger, Unbalanced};
pub use matching::{Matcher, Matches};
pub use plan::{ColumnPair, CompareSpec, Plan, Sides, make_plan};
pub use problem::{Kind, Lines, Note, PlanProblem, ReadProblem, Side};
pub use table::Table;

/// Long work is done in steps, so that the one who asked can show progress or stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    More,
    Done,
}
