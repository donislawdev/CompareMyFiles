//! How the rest of a file writes its numbers and dates, for a column that does not show it.
//!
//! `1,500` alone can be read in two ways. It is 1500 when another column of the file has
//! `1,234.50` and most rows of the other file agree as well. Another column alone is not enough,
//! because `52.2297` on a map says nothing about money. This is looked at only before a question,
//! so it costs nothing where nobody would ask.

use alloc::vec;
use alloc::vec::Vec;

use crate::profile::Profile;
use crate::value::{NOTATIONS, Value, ValueKind, Ways};
use crate::{Notation, Side, Step, Table, Unclear};

/// Something to ask the person, unless the files show the answer.
#[derive(Debug, Clone, Copy)]
pub struct Question {
    pub unclear: Unclear,
    /// The ways in which most rows of the two files agree.
    pub(crate) likely: Ways,
}

pub struct HabitSearch {
    questions: Vec<Question>,
    waiting: vec::IntoIter<(Side, usize)>,
    current: Option<Current>,
    found: Vec<Habit>,
}

struct Current {
    side: Side,
    column: usize,
    row: usize,
    profile: Profile,
}

/// A column with a value that only one notation allows.
struct Habit {
    side: Side,
    kind: ValueKind,
    notation: usize,
}

impl HabitSearch {
    #[must_use]
    pub fn new(tables: [&Table; 2], questions: Vec<Question>) -> Self {
        let is_open = |side: Side| questions.iter().any(|q| q.unclear.open[side.index()]);
        let columns = |side: Side| {
            let columns = 0..tables[side.index()].names().len();
            columns.map(move |column| (side, column))
        };
        let open = Side::BOTH.into_iter().filter(|&side| is_open(side));
        let waiting: Vec<_> = open.flat_map(columns).collect();
        Self {
            questions,
            waiting: waiting.into_iter(),
            current: None,
            found: Vec::new(),
        }
    }

    /// Looks at about this many cells.
    pub fn step(&mut self, tables: [&Table; 2], cells: usize) -> Step {
        let next = |(side, column)| Current {
            side,
            column,
            row: 0,
            profile: Profile::NEW,
        };
        let current = self.current.take();
        let Some(mut current) = current.or_else(|| self.waiting.next().map(next)) else {
            return Step::Done;
        };
        let table = tables[current.side.index()];
        let until = table.rows().min(current.row.saturating_add(cells));
        for row in current.row..until {
            let cell = table.cell(current.column, row);
            current.profile.add(cell, Value::read(cell));
            if current.profile.is_text() {
                return Step::More;
            }
        }
        current.row = until;
        if until < table.rows() {
            self.current = Some(current);
        } else {
            self.found.extend(current.habit());
        }
        Step::More
    }

    /// Adds what the files show to the notation, and returns the questions that are answered
    /// now, each for one file.
    ///
    /// # Errors
    /// The questions, when the files answer none of them.
    pub fn finish(self, notation: &mut Notation) -> Result<Vec<Unclear>, Vec<Question>> {
        let mut answered = Vec::new();
        for Question { unclear, likely } in &self.questions {
            let (kind, mut likely) = (unclear.kind, *likely);
            let is_open = |side: &Side| unclear.open[side.index()];
            for side in Side::BOTH.into_iter().filter(is_open) {
                if notation.said(kind, side).is_none()
                    && let Some(habit) = self.habit(kind, side)
                    && !likely.with(side, habit).is_empty()
                {
                    likely = likely.with(side, habit);
                    notation.say(kind, side, habit);
                    let open = Side::BOTH.map(|other| other == side);
                    answered.push(Unclear { open, ..*unclear });
                }
            }
        }
        if answered.is_empty() {
            Err(self.questions)
        } else {
            Ok(answered)
        }
    }

    /// Nothing also when the columns of the file do not agree.
    fn habit(&self, kind: ValueKind, side: Side) -> Option<usize> {
        let habits = self.found.iter();
        let mut of_file = habits.filter(|habit| habit.kind == kind && habit.side == side);
        let notation = of_file.next()?.notation;
        let is_same = |habit: &Habit| habit.notation == notation;
        of_file.all(is_same).then_some(notation)
    }
}

impl Current {
    fn habit(&self) -> Option<Habit> {
        let side = self.side;
        [ValueKind::Number, ValueKind::Date]
            .into_iter()
            .find_map(|kind| {
                let allowed = self.profile.allows(kind);
                let notation = NOTATIONS
                    .into_iter()
                    .find(|&n| allowed[n] && !allowed[1 - n])?;
                Some(Habit {
                    side,
                    kind,
                    notation,
                })
            })
    }
}
