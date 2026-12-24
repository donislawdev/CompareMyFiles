//! Matching rows, comparing values and naming the reasons, on data already in memory.
//!
//! This crate has no `std` on purpose. The compiler then refuses a file, a console, a
//! clock or a thread here, so a result can depend only on the data and the settings.
#![no_std]

extern crate alloc;

mod allowed;
mod cell;
mod cells;
mod columns;
mod comparer;
mod damage;
mod differences;
mod empty_word;
mod explain;
mod fold;
mod groups;
mod habit;
mod header;
mod in_order;
mod items;
mod judge;
mod key;
mod key_values;
mod ledger;
mod letters;
mod likeness;
mod logical;
mod longest;
mod matches;
mod matching;
mod near_keys;
mod notation;
mod outline;
mod pair;
mod plan;
mod planner;
mod problem;
mod profile;
mod reason;
mod renamed;
mod sample;
mod settle;
mod spec;
mod table;
mod value;
mod value_index;

pub use allowed::{Allowed, Distance};
pub use cell::{Cell, CellKind};
pub use cells::{Cells, CellsBuilder, Column};
pub use columns::is_same_name;
pub use comparer::Comparer;
pub use differences::{Cause, Detail, Differences, RowState};
pub use habit::{HabitSearch, Question};
pub use header::{doubt, row_below_title};
pub use in_order::OrderMatcher;
pub use items::{ItemCount, Items, Repeated};
pub use key::KeySearch;
pub use key_values::KeyValues;
pub use ledger::{Count, Ledger, Unbalanced};
pub use letters::is_hidden;
pub use matches::{InOrder, Matches};
pub use matching::Matcher;
pub use near_keys::{NearKey, NearSearch};
pub use notation::{DateOrder, DecimalSign, Notation};
pub use pair::{ColumnPair, KeyGuess, Side};
pub use plan::{MatchedBy, Plan, Sides};
pub use planner::Planner;
pub use problem::{Kind, Lines, Note, Places, PlanProblem, ReadProblem, Seen, Unclear};
pub use reason::{Reason, Reasons};
pub use renamed::{Renamed, RenamedSearch};
pub use settle::Resettler;
pub use spec::{CompareSpec, RowsBy};
pub use table::{Table, letters};
pub use value::ValueKind;

/// Long work is done in steps, so that the one who asked can show progress or stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    More,
    Done,
}
