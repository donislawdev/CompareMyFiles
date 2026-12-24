//! What a comparison ends with: a result, or why there is none.

use compare_core::{
    Differences, Items, KeyGuess, Ledger, Matches, NearKey, Plan, PlanProblem, Renamed, Table,
    Unbalanced, Unclear,
};

#[derive(Debug)]
pub struct Outcome {
    /// What was compared. Rows are counted in these tables, and a list has no header in them.
    pub tables: [Table; 2],
    pub plan: Plan,
    pub matches: Matches,
    pub differences: Differences,
    pub ledger: Ledger,
    /// The items of two lists, and nothing for two tables.
    pub items: Option<Items>,
    /// Columns with different names that look like one, with exact counts.
    pub renamed: Vec<Renamed>,
    /// A key that would do, when the one the person gave leads almost nowhere.
    pub better_key: Option<KeyGuess>,
    /// Rows without a partner whose keys are almost the same as one in the other file.
    pub near_keys: Vec<NearKey>,
    /// Columns that do not show how they are written and were read like the rest of the file.
    /// Each of them is about one file.
    pub answered: Vec<Unclear>,
}

impl Outcome {
    /// Whether the files differ in anything. A column only one of them has is a difference, and
    /// so is an item that repeats a different number of times.
    #[must_use]
    pub fn differs(&self) -> bool {
        if let Some(items) = &self.items {
            return items.differ();
        }
        self.ledger.changed > 0
            || self.ledger.files.iter().any(|file| file.alone > 0)
            || self.plan.alone.iter().any(|columns| !columns.is_empty())
    }
}

/// Why there is no result.
#[derive(Debug)]
pub enum Stop {
    Settings(Refusal),
    /// A mistake of this program.
    Unbalanced(Unbalanced),
}

/// Every reason why the settings do not fit the files.
#[derive(Debug)]
pub struct Refusal {
    /// The rows in the problems are counted in these tables.
    pub tables: [Table; 2],
    pub problems: Vec<PlanProblem>,
}
