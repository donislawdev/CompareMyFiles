//! Comparing the values of rows that belong together, and what follows from it.

use compare_core::{
    Comparer, Differences, HabitSearch, ItemCount, Items, Matches, Plan, Renamed, RenamedSearch,
    Resettler, Step,
};

use crate::Stop;
use crate::task::{CELLS_IN_STEP, ROWS_IN_STEP, Task};

pub enum Comparing {
    Values(Matches, Box<Comparer>),
    /// Before a question about them, the rest of the file is asked how it is written.
    Habits(Matches, Box<HabitSearch>),
    /// Rows with a repeated key are put together again, now that their values can be read.
    Resettling(Differences, Box<Resettler>),
    Renaming(Matches, Differences, Box<RenamedSearch>),
    Counting(Matches, Differences, Box<ItemCount>),
    Done(Box<Found>),
}

pub struct Found {
    pub matches: Matches,
    pub differences: Differences,
    /// Only for lists: the items, and the rows of each list that they stand in.
    pub items: Option<(Items, [u64; 2])>,
    /// Only for tables.
    pub renamed: Vec<Renamed>,
}

impl Comparing {
    pub fn new(task: &Task, plan: &Plan, matches: Matches) -> Self {
        let comparer = Comparer::new(task.sides(plan));
        Self::Values(matches, Box::new(comparer))
    }

    /// Does a piece of the work, until it is `Done`.
    pub fn step(self, task: &mut Task, plan: &mut Plan) -> Result<Self, Stop> {
        Ok(match self {
            Self::Values(matches, comparer) => compare(task, plan, matches, comparer),
            Self::Habits(matches, search) => match task.ask_the_rest(plan, search)? {
                Some(search) => Self::Habits(matches, search),
                None => Self::new(task, plan, matches),
            },
            Self::Resettling(differences, settler) => resettle(task, plan, differences, settler),
            Self::Renaming(matches, differences, mut search) => {
                if search.step(task.both(), &matches, CELLS_IN_STEP) == Step::More {
                    return Ok(Self::Renaming(matches, differences, search));
                }
                Self::Done(Box::new(Found {
                    matches,
                    differences,
                    items: None,
                    renamed: search.finish(),
                }))
            }
            Self::Counting(matches, differences, mut count) => {
                if count.step(task.sides(plan), &matches, ROWS_IN_STEP) == Step::More {
                    return Ok(Self::Counting(matches, differences, count));
                }
                Self::Done(Box::new(Found {
                    matches,
                    differences,
                    items: Some(count.finish()),
                    renamed: Vec::new(),
                }))
            }
            Self::Done(found) => Self::Done(found),
        })
    }
}

fn compare(task: &Task, plan: &Plan, matches: Matches, mut comparer: Box<Comparer>) -> Comparing {
    let sides = task.sides(plan);
    if comparer.step(sides, &matches, CELLS_IN_STEP) == Step::More {
        return Comparing::Values(matches, comparer);
    }
    match comparer.finish() {
        Ok(differences) if plan.is_list() => {
            let count = Box::new(ItemCount::new(&matches));
            Comparing::Counting(matches, differences, count)
        }
        Ok(differences) => {
            let settler = Resettler::new(sides, matches, &differences);
            Comparing::Resettling(differences, Box::new(settler))
        }
        Err(questions) => {
            let search = HabitSearch::new(task.both(), questions);
            Comparing::Habits(matches, Box::new(search))
        }
    }
}

fn resettle(
    task: &Task,
    plan: &Plan,
    differences: Differences,
    mut settler: Box<Resettler>,
) -> Comparing {
    if settler.step(task.sides(plan), ROWS_IN_STEP) == Step::More {
        return Comparing::Resettling(differences, settler);
    }
    let (matches, is_other) = settler.finish();
    if is_other {
        return Comparing::new(task, plan, matches);
    }
    let search = RenamedSearch::new(task.both(), plan, &matches);
    Comparing::Renaming(matches, differences, Box::new(search))
}
