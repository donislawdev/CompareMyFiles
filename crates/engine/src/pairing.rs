//! Finding which row of one file belongs to which row of the other.

use compare_core::{
    HabitSearch, KeySearch, KeyValues, MatchedBy, Matcher, Matches, NearSearch, OrderMatcher, Plan,
    Side, Step, Table,
};

use crate::Stop;
use crate::task::{CELLS_IN_STEP, ROWS_IN_STEP, Task};

/// When not even one row in this many finds a partner, the key the person gave is doubtful.
const FEW: usize = 10;

pub enum Pairing {
    /// Without a key, by the order of the rows.
    InOrder(Box<OrderMatcher>),
    ByText(Box<Matcher>),
    /// Keys without a partner may be numbers or dates written in another way.
    KeyValues(Matches, Box<KeyValues>),
    /// Before a question about them, the rest of the file is asked how it is written.
    Habits(Matches, Box<HabitSearch>),
    ByValue(Matches, Box<Matcher>),
    /// They may also differ in a space or in letter case.
    Nearby(Matches, Box<NearSearch>),
    /// Some do. The same search again, only for what does not make another key.
    Allowed(Matches, Box<NearSearch>),
    Loosely(Box<Matcher>),
    /// Almost no row has a partner, so another key is looked for, only to tell the person.
    Doubting(Matches, Box<KeySearch>),
    Done(Matches),
}

impl Pairing {
    pub fn new(task: &Task, plan: &Plan) -> Self {
        let sides = task.sides(plan);
        if plan.by == MatchedBy::Order {
            Self::InOrder(Box::new(OrderMatcher::new(sides)))
        } else {
            Self::ByText(Box::new(Matcher::new(sides)))
        }
    }

    /// Does a piece of the work, until it is `Done`.
    pub fn step(self, task: &mut Task, plan: &mut Plan) -> Result<Self, Stop> {
        Ok(match self {
            Self::InOrder(mut matcher) => match matcher.step(task.sides(plan), CELLS_IN_STEP) {
                Step::More => Self::InOrder(matcher),
                Step::Done => Self::Done(matcher.finish()),
            },
            Self::ByText(matcher) => by_text(task, plan, matcher),
            Self::KeyValues(matches, keys) => read_keys(task, plan, matches, keys),
            Self::Habits(matches, search) => match task.ask_the_rest(plan, search)? {
                Some(search) => Self::Habits(matches, search),
                None => key_values(plan, matches),
            },
            Self::ByValue(by_text, matcher) => by_value(task, plan, by_text, matcher),
            Self::Nearby(matches, search) => look_nearby(task, plan, matches, search),
            Self::Allowed(matches, search) => look_allowed(task, plan, matches, search),
            Self::Loosely(matcher) => loosely(task, plan, matcher),
            Self::Doubting(matches, search) => doubt(task, matches, search),
            Self::Done(matches) => Self::Done(matches),
        })
    }
}

fn by_text(task: &Task, plan: &Plan, mut matcher: Box<Matcher>) -> Pairing {
    if matcher.step(task.sides(plan), ROWS_IN_STEP) == Step::More {
        return Pairing::ByText(matcher);
    }
    let matches = matcher.finish();
    if plan.notation.exact || is_settled(&matches) && !plan.notation.is_mixed() {
        return matched(task, plan, matches);
    }
    key_values(plan, matches)
}

fn key_values(plan: &Plan, matches: Matches) -> Pairing {
    let keys = Box::new(KeyValues::new(plan.key.clone()));
    Pairing::KeyValues(matches, keys)
}

fn read_keys(task: &Task, plan: &Plan, matches: Matches, mut keys: Box<KeyValues>) -> Pairing {
    if keys.step(task.both(), &matches, &plan.notation, ROWS_IN_STEP) == Step::More {
        return Pairing::KeyValues(matches, keys);
    }
    match keys.finish() {
        Ok(Some(ways)) => {
            let matcher = Matcher::by_value(task.sides(plan), ways);
            Pairing::ByValue(matches, Box::new(matcher))
        }
        Ok(None) => nearby(task, plan, matches),
        Err(questions) => {
            let search = HabitSearch::new(task.both(), questions);
            Pairing::Habits(matches, Box::new(search))
        }
    }
}

fn by_value(task: &Task, plan: &Plan, by_text: Matches, mut matcher: Box<Matcher>) -> Pairing {
    if matcher.step(task.sides(plan), ROWS_IN_STEP) == Step::More {
        return Pairing::ByValue(by_text, matcher);
    }
    nearby(task, plan, matcher.finish_or(by_text))
}

fn nearby(task: &Task, plan: &Plan, matches: Matches) -> Pairing {
    if is_settled(&matches) {
        return matched(task, plan, matches);
    }
    let search = Box::new(NearSearch::new(&matches));
    Pairing::Nearby(matches, search)
}

fn look_nearby(
    task: &mut Task,
    plan: &Plan,
    matches: Matches,
    mut search: Box<NearSearch>,
) -> Pairing {
    if search.step(task.sides(plan), &matches, ROWS_IN_STEP) == Step::More {
        return Pairing::Nearby(matches, search);
    }
    task.near_keys = search.finish();
    let search = NearSearch::allowed(task.sides(plan), &matches);
    match search.filter(|_| !task.near_keys.is_empty()) {
        // One such key is enough to know that matching again will help.
        Some(_) if task.near_keys.iter().any(|near| near.is_allowed(plan)) => {
            loosen(task, plan, &matches)
        }
        Some(search) => Pairing::Allowed(matches, Box::new(search)),
        None => matched(task, plan, matches),
    }
}

fn look_allowed(
    task: &Task,
    plan: &Plan,
    matches: Matches,
    mut search: Box<NearSearch>,
) -> Pairing {
    if search.step(task.sides(plan), &matches, ROWS_IN_STEP) == Step::More {
        return Pairing::Allowed(matches, search);
    }
    if search.finish().is_empty() {
        return matched(task, plan, matches);
    }
    loosen(task, plan, &matches)
}

fn loosen(task: &Task, plan: &Plan, matches: &Matches) -> Pairing {
    let matcher = Matcher::loosely(task.sides(plan), matches);
    Pairing::Loosely(Box::new(matcher))
}

fn loosely(task: &mut Task, plan: &Plan, mut matcher: Box<Matcher>) -> Pairing {
    if matcher.step(task.sides(plan), ROWS_IN_STEP) == Step::More {
        return Pairing::Loosely(matcher);
    }
    // They were counted for rows some of which have a partner now.
    task.near_keys.clear();
    nearby(task, plan, matcher.finish())
}

fn matched(task: &Task, plan: &Plan, matches: Matches) -> Pairing {
    let tables = task.both();
    let [first, second] = tables.map(Table::rows);
    if plan.by == MatchedBy::ChosenKey || matches.pairs() >= first.min(second).div_ceil(FEW) {
        return Pairing::Done(matches);
    }
    let mut pairs = plan.key.clone();
    pairs.extend(&plan.compared);
    pairs.sort_unstable_by_key(|pair| pair.first);
    let search = Box::new(KeySearch::new(tables, pairs.clone(), &pairs));
    Pairing::Doubting(matches, search)
}

fn doubt(task: &mut Task, matches: Matches, mut search: Box<KeySearch>) -> Pairing {
    if search.step(task.both(), ROWS_IN_STEP) == Step::More {
        return Pairing::Doubting(matches, search);
    }
    task.better_key = search.finish().ok();
    Pairing::Done(matches)
}

/// Whether one of the files has no row left that could still find a partner.
fn is_settled(matches: &Matches) -> bool {
    Side::BOTH
        .iter()
        .any(|&side| matches.alone(side).is_empty())
}
