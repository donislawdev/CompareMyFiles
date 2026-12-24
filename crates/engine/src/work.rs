//! A comparison from the settings to the result, in steps that can be stopped between.

use compare_core::{
    ColumnPair, CompareSpec, Ledger, Matches, Plan, PlanProblem, Planner, RowsBy, Step, Table,
    Unbalanced,
};

use crate::comparing::{Comparing, Found};
use crate::pairing::Pairing;
use crate::task::{ROWS_IN_STEP, Task};
use crate::{File, Header, Outcome, Refusal, Stop};

/// Two files that were read. They can be compared again with other settings.
#[derive(Debug)]
pub struct Comparison {
    pub first: File,
    pub second: File,
    /// Both files have the same bytes. Only the one who loaded them can tell.
    pub identical: bool,
}

/// A comparison under way.
pub struct Work {
    task: Task,
    stage: Stage,
}

pub enum Progress {
    More(Box<Work>),
    Done(Box<Outcome>),
}

enum Stage {
    Planning(Box<Planner>),
    Pairing(Plan, Pairing),
    Comparing(Plan, Comparing),
}

impl Comparison {
    /// Two files with one column each are lists, unless the person said something about their
    /// header or about matching the rows of two tables.
    ///
    /// # Errors
    /// Every reason why these settings do not fit these files, as far as names can tell.
    pub fn start(&self, spec: &CompareSpec) -> Result<Work, Refusal> {
        let files = [&self.first.table, &self.second.table];
        let layouts = [&self.first.layout, &self.second.layout];
        // The same bytes read in two ways are two different tables.
        let identical = self.identical && layouts[0] == layouts[1];
        let are_tables = spec.rows != RowsBy::default()
            || !spec.same_columns.is_empty()
            || !spec.ignored_columns.is_empty()
            || layouts.iter().any(|l| matches!(l.header, Header::In(_)));
        if let [Some((one, first)), Some((other, second))] = files.map(Table::as_list)
            && !are_tables
        {
            let tables = [one, other];
            if spec.allowed.distance.is_some() || !spec.allowed.empty_words.is_empty() {
                let problems = vec![PlanProblem::OnlyForTables];
                return Err(Refusal { tables, problems });
            }
            let plan = Plan::of_lists(ColumnPair { first, second }, spec);
            let task = Task::new(tables, identical);
            let stage = Stage::pairing(&task, plan);
            return Ok(Work { task, stage });
        }
        let tables = files.map(Clone::clone);
        match Planner::new(files, spec, identical) {
            Ok(planner) => Ok(Work {
                task: Task::new(tables, identical),
                stage: Stage::Planning(Box::new(planner)),
            }),
            Err(problems) => Err(Refusal { tables, problems }),
        }
    }
}

impl Work {
    /// Does a piece of the work. The result comes with the last one.
    ///
    /// # Errors
    /// The reason why there will be no result.
    pub fn step(self) -> Result<Progress, Stop> {
        let Self { mut task, stage } = self;
        let stage = match stage {
            Stage::Planning(mut planner) => {
                if planner.step(task.both(), ROWS_IN_STEP) == Step::More {
                    Stage::Planning(planner)
                } else {
                    let plan = planner.finish().map_err(|all| task.refused(all))?;
                    Stage::pairing(&task, plan)
                }
            }
            Stage::Pairing(mut plan, pairing) => match pairing.step(&mut task, &mut plan)? {
                Pairing::Done(matches) => {
                    let comparing = Comparing::new(&task, &plan, matches);
                    Stage::Comparing(plan, comparing)
                }
                pairing => Stage::Pairing(plan, pairing),
            },
            Stage::Comparing(mut plan, comparing) => match comparing.step(&mut task, &mut plan)? {
                Comparing::Done(found) => {
                    let outcome = finish(task, plan, *found)?;
                    return Ok(Progress::Done(Box::new(outcome)));
                }
                comparing => Stage::Comparing(plan, comparing),
            },
        };
        Ok(Progress::More(Box::new(Self { task, stage })))
    }
}

impl Stage {
    /// Files with the same bytes have the same rows in the same places. The items of such lists
    /// still have to be counted.
    fn pairing(task: &Task, plan: Plan) -> Self {
        let pairing = if task.identical && !plan.is_list() {
            Pairing::Done(Matches::identical(task.tables[0].rows()))
        } else {
            Pairing::new(task, &plan)
        };
        Self::Pairing(plan, pairing)
    }
}

fn finish(task: Task, plan: Plan, found: Found) -> Result<Outcome, Stop> {
    let Found {
        matches,
        differences,
        items,
        renamed,
    } = found;
    let ledger = Ledger::new(task.sides(&plan), &matches, &differences);
    let ledger = ledger.map_err(Stop::Unbalanced)?;
    let items = match items {
        Some((items, rows)) => {
            // Every row is an item or has nothing but spaces, and no row may get lost between.
            let without_key = matches.without_key.map(|rows| rows as u64);
            let all = [rows[0] + without_key[0], rows[1] + without_key[1]];
            if ledger.files.map(|file| file.rows) != all {
                return Err(Stop::Unbalanced(Unbalanced(ledger)));
            }
            Some(items)
        }
        None => None,
    };
    Ok(Outcome {
        tables: task.tables,
        plan,
        matches,
        differences,
        ledger,
        items,
        renamed,
        better_key: task.better_key,
        near_keys: task.near_keys,
        answered: task.answered,
    })
}
