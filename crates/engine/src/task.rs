//! What is compared, and what was noticed on the way.

use compare_core::{
    HabitSearch, KeyGuess, NearKey, Plan, PlanProblem, Sides, Step, Table, Unclear,
};

use crate::{Refusal, Stop};

/// One step is a few hundredths of a second, so a window answers in between.
pub const ROWS_IN_STEP: usize = 100_000;
pub const CELLS_IN_STEP: usize = 1_000_000;

pub struct Task {
    pub tables: [Table; 2],
    /// Both files have the same bytes, read in the same way.
    pub identical: bool,
    pub better_key: Option<KeyGuess>,
    pub near_keys: Vec<NearKey>,
    pub answered: Vec<Unclear>,
}

impl Task {
    pub const fn new(tables: [Table; 2], identical: bool) -> Self {
        Self {
            tables,
            identical,
            better_key: None,
            near_keys: Vec::new(),
            answered: Vec::new(),
        }
    }

    pub const fn both(&self) -> [&Table; 2] {
        self.tables.each_ref()
    }

    pub const fn sides<'a>(&'a self, plan: &'a Plan) -> Sides<'a> {
        let [first, second] = &self.tables;
        Sides {
            first,
            second,
            plan,
        }
    }

    pub fn refused(&self, problems: Vec<PlanProblem>) -> Stop {
        let tables = self.tables.clone();
        Stop::Settings(Refusal { tables, problems })
    }

    /// Before the person is asked how a column is written, the rest of the file is. Gives the
    /// search back until it is finished, and then the plan has the answers.
    pub fn ask_the_rest(
        &mut self,
        plan: &mut Plan,
        mut search: Box<HabitSearch>,
    ) -> Result<Option<Box<HabitSearch>>, Stop> {
        if search.step(self.both(), CELLS_IN_STEP) == Step::More {
            return Ok(Some(search));
        }
        let found = search.finish(&mut plan.notation).map_err(|questions| {
            let unclear = questions.into_iter().map(|question| question.unclear);
            self.refused(unclear.map(PlanProblem::Unclear).collect())
        })?;
        self.answered.extend(found);
        Ok(None)
    }
}
