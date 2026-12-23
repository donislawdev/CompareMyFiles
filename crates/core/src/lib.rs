//! Matching rows, comparing values and naming the reasons, on data already in memory.
//!
//! This crate has no `std` on purpose. The compiler then refuses a file, a console, a
//! clock or a thread here, so a result can depend only on the data and the settings.
#![no_std]

extern crate alloc;

mod cells;
mod differences;
mod key;
mod ledger;
mod matching;
mod pair;
mod plan;
mod planner;
mod problem;
mod renamed;
mod sample;
mod table;

pub use cells::{Cells, CellsBuilder, Column};
pub use differences::{Comparer, Differences};
pub use key::KeySearch;
pub use ledger::{Count, Ledger, Unbalanced};
pub use matching::{Matcher, Matches};
pub use pair::{ColumnPair, KeyGuess, Side};
pub use plan::{CompareSpec, Plan, Sides, is_same_name};
pub use planner::Planner;
pub use problem::{Kind, Lines, Note, PlanProblem, ReadProblem};
pub use renamed::{Renamed, RenamedSearch};
pub use table::Table;

/// Long work is done in steps, so that the one who asked can show progress or stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    More,
    Done,
}
