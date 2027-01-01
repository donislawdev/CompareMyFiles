//! Rows whose keys are one value written in two ways, such as `1 001` and `1001`.
//!
//! Rows are matched by the text of their keys first. Only the keys left without a partner are
//! read as numbers and dates, so files written alike cost nothing here.

use alloc::vec::Vec;
use core::mem;

use crate::habit::Question;
use crate::judge::Judge;
use crate::likeness::ColumnWays;
use crate::sample::hash;
use crate::table::PairedColumn;
use crate::value::{NOTATIONS, Value, Ways, ways};
use crate::value_index::ValueIndex;
use crate::{ColumnPair, Matches, Notation, Side, Step, Table};

pub struct KeyValues {
    key: Vec<ColumnPair>,
    stage: Stage,
    row: usize,
    found: ColumnWays,
    questions: Vec<Question>,
}

enum Stage {
    /// Puts the rows of the first file into a table, and then looks for those of the second.
    Collecting(Leftovers),
    Searching(Leftovers),
    Judging(Judge, Meetings),
}

/// Rows of the first file without a partner, and those of the second one that they meet.
#[derive(Default)]
struct Leftovers {
    index: ValueIndex,
    meetings: Meetings,
}

/// Keys of the two files that are one value although their texts differ.
#[derive(Default, Clone, Copy)]
struct Meetings {
    /// For each way to read them.
    by_way: [[Option<Meeting>; 2]; 2],
    /// Some of them are a sign that both files are written alike.
    alike: bool,
}

#[derive(Clone, Copy)]
struct Meeting {
    rows: usize,
    /// All pairs of rows that meet, as one number.
    pairs: u64,
    example: [u32; 2],
}

impl Meetings {
    fn ways(&self) -> Ways {
        Ways::where_true(|a, b| self.by_way[a][b].is_some())
    }

    /// Adds two rows that meet when the second file has any of these notations.
    fn add(&mut self, first: usize, seconds: &[usize], rows: [u32; 2]) {
        for &second in seconds {
            let meeting = self.by_way[first][second].get_or_insert(Meeting {
                rows: 0,
                pairs: 0,
                example: rows,
            });
            meeting.rows += 1;
            meeting.pairs = meeting.pairs.wrapping_add(hash(&rows));
        }
    }
}

impl KeyValues {
    pub fn new(key: Vec<ColumnPair>) -> Self {
        Self {
            key,
            stage: Stage::Collecting(Leftovers::default()),
            row: 0,
            found: Vec::new(),
            questions: Vec::new(),
        }
    }

    /// Handles about this many rows.
    pub fn step(
        &mut self,
        tables: [&Table; 2],
        matches: &Matches,
        notation: &Notation,
        rows: usize,
    ) -> Step {
        let Some(&pair) = self.key.get(self.found.len()) else {
            return Step::Done;
        };
        let column = PairedColumn { tables, pair };
        let from = self.row;
        match mem::replace(&mut self.stage, Stage::Collecting(Leftovers::default())) {
            Stage::Collecting(mut left) => {
                let alone = matches.alone(Side::First);
                self.row = alone.len().min(from.saturating_add(rows));
                for &row in &alone[from..self.row] {
                    left.index.add(tables[0], pair.first, row);
                }
                self.stage = if self.row < alone.len() {
                    Stage::Collecting(left)
                } else {
                    self.row = 0;
                    Stage::Searching(left)
                };
            }
            Stage::Searching(mut left) => {
                let alone = matches.alone(Side::Second);
                self.row = alone.len().min(from.saturating_add(rows));
                for &row in &alone[from..self.row] {
                    left.search(column, row);
                }
                if self.row < alone.len() {
                    self.stage = Stage::Searching(left);
                } else if left.meetings.ways().is_empty() && !notation.is_mixed() {
                    self.next_column(None);
                } else {
                    let is_sign = left.meetings.alike;
                    let judge = Judge::new(if is_sign { Ways::ALIKE } else { Ways::ALL });
                    self.stage = Stage::Judging(judge, left.meetings);
                }
            }
            Stage::Judging(mut judge, meetings) => {
                if judge.step(column, matches, rows) == Step::More {
                    self.stage = Stage::Judging(judge, meetings);
                } else {
                    let way = self.decide(column, judge, &meetings, notation);
                    self.next_column(way);
                }
            }
        }
        Step::More
    }

    /// The ways to read the key, when a column of it needs one.
    ///
    /// # Errors
    /// Every column where it depends on the notation which rows belong together.
    pub fn finish(self) -> Result<Option<ColumnWays>, Vec<Question>> {
        if self.questions.is_empty() {
            let is_needed = self.found.iter().any(Option::is_some);
            Ok(is_needed.then_some(self.found))
        } else {
            Err(self.questions)
        }
    }

    fn next_column(&mut self, way: Option<[usize; 2]>) {
        self.found.push(way);
        self.row = 0;
    }

    fn decide(
        &mut self,
        column: PairedColumn,
        judge: Judge,
        meetings: &Meetings,
        notation: &Notation,
    ) -> Option<[usize; 2]> {
        let judgement = judge.finish(notation)?;
        let met = |[a, b]: [usize; 2]| meetings.by_way[a][b];
        let first = judgement.ways.all().next()?;
        let pairs = |way| met(way).map(|meeting| meeting.pairs);
        let same_rows = |way| pairs(way) == pairs(first);
        if judgement.ways.all().all(same_rows) {
            // Files written in different ways cannot be matched by text, whatever is left over.
            let is_mixed = judgement.ways.and(Ways::ALIKE).is_empty();
            return (is_mixed || met(first).is_some()).then_some(first);
        }
        let meeting = judgement.ways.all().find_map(met)?;
        let rows = |way| met(way).map_or(0, |meeting| meeting.rows);
        let question = judgement.question(column, meeting.example, rows);
        self.questions.push(question);
        None
    }
}

impl Leftovers {
    /// Finds the rows of the first file that this row of the second one meets.
    fn search(&mut self, column: PairedColumn, other: u32) {
        let cell = column.cell(Side::Second, other as usize);
        let cell_of = |row: u32| column.cell(Side::First, row as usize);
        let value = Value::read(cell);
        for (exact, seconds) in value.iter().flat_map(Value::readings) {
            let is_clear = seconds.len() > 1;
            let found = self.index.find(column.tables[0], column.pair.first, exact);
            for (first, row) in NOTATIONS.into_iter().zip(found) {
                if let Some(row) = row.filter(|&row| cell_of(row).text != cell.text) {
                    self.meetings.alike |= !is_clear && ways(cell_of(row), cell) == Ways::ALIKE;
                    self.meetings.add(first, seconds, [row, other]);
                }
            }
        }
    }
}
