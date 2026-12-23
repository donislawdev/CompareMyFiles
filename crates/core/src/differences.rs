//! Which pairs of rows differ, and which only write the same values in another way.

use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use crate::habit::Question;
use crate::judge::{Judge, Judgement};
use crate::matches::number;
use crate::table::PairedColumn;
use crate::value::{Value, Ways};
use crate::{ColumnPair, Matches, Side, Sides, Step};

/// What the compared values of a pair of rows say. The strongest of them counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowState {
    Same,
    /// Every value is the same, and at least one is written in another way.
    Rewritten,
    Changed,
}

/// A column with the same values written in another way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rewritten {
    pub pair: ColumnPair,
    pub rows: u64,
    /// One such row of the first file.
    pub example: u32,
}

/// Compares column after column, because the values of a column lie next to each other.
pub struct Comparer {
    rows: Vec<RowState>,
    rewritten: Vec<Rewritten>,
    questions: Vec<Question>,
    column: usize,
    row: usize,
    stage: Stage,
    /// Rows of the current column with texts that differ and still can be one value.
    doubtful: Vec<(u32, Ways)>,
}

enum Stage {
    Texts(Judge),
    Judging(Judge),
    /// The files are written in different ways, so the same text can have two values.
    SameTexts([usize; 2]),
}

impl Stage {
    const fn new(is_exact: bool) -> Self {
        Self::Texts(Judge::given_pairs(is_exact))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Differences {
    rows: Vec<RowState>,
    /// In the order of the compared columns.
    pub rewritten: Vec<Rewritten>,
}

impl Differences {
    /// What came out of comparing this row of the first file with its partner.
    #[must_use]
    pub fn of(&self, first: usize) -> RowState {
        self.rows[first]
    }
}

impl Comparer {
    #[must_use]
    pub fn new(sides: Sides) -> Self {
        Self {
            rows: vec![RowState::Same; sides.first.rows()],
            rewritten: Vec::new(),
            questions: Vec::new(),
            column: 0,
            row: 0,
            stage: Stage::new(sides.plan.notation.exact),
            doubtful: Vec::new(),
        }
    }

    /// Compares about this many cells.
    pub fn step(&mut self, sides: Sides, matches: &Matches, cells: usize) -> Step {
        let Some(&pair) = sides.plan.compared.get(self.column) else {
            return Step::Done;
        };
        let tables = [sides.first, sides.second];
        let column = PairedColumn { tables, pair };
        let until = self.rows.len().min(self.row.saturating_add(cells));
        let next = Stage::new(sides.plan.notation.exact);
        match mem::replace(&mut self.stage, next) {
            Stage::Texts(mut judge) => {
                self.compare_texts(column, matches, &mut judge, until);
                if until < self.rows.len() {
                    self.row = until;
                    self.stage = Stage::Texts(judge);
                } else if self.doubtful.is_empty() && !sides.plan.notation.is_mixed() {
                    self.next_column();
                } else {
                    self.row = 0;
                    self.stage = Stage::Judging(judge);
                }
            }
            Stage::Judging(mut judge) => {
                if judge.step(column, matches, cells) == Step::More {
                    self.stage = Stage::Judging(judge);
                    return Step::More;
                }
                let judgement = judge.finish(&sides.plan.notation);
                self.settle(column, matches, judgement);
                self.row = 0;
                let ways = judgement.map_or(Ways::NONE, |judgement| judgement.ways);
                let mut all = ways.all();
                match (all.next(), all.next()) {
                    (Some(way), None) if way[0] != way[1] => self.stage = Stage::SameTexts(way),
                    _ => self.next_column(),
                }
            }
            Stage::SameTexts(way) => {
                self.compare_same_texts(column, matches, way, until);
                if until < self.rows.len() {
                    self.row = until;
                    self.stage = Stage::SameTexts(way);
                } else {
                    self.next_column();
                }
            }
        }
        Step::More
    }

    /// # Errors
    /// Every column where the result depends on how its values are read.
    pub fn finish(self) -> Result<Differences, Vec<Question>> {
        if self.questions.is_empty() {
            Ok(Differences {
                rows: self.rows,
                rewritten: self.rewritten,
            })
        } else {
            Err(self.questions)
        }
    }

    fn next_column(&mut self) {
        self.doubtful.clear();
        self.row = 0;
        self.column += 1;
    }

    fn compare_texts(
        &mut self,
        column: PairedColumn,
        matches: &Matches,
        judge: &mut Judge,
        until: usize,
    ) {
        for row in self.row..until {
            let Some(partner) = matches.partner(row) else {
                continue;
            };
            let first = column.cell(Side::First, row);
            let second = column.cell(Side::Second, partner);
            if first == second {
                continue;
            }
            let ways = judge.add_pair(first, second);
            if ways.is_empty() {
                self.rows[row] = RowState::Changed;
            } else {
                self.doubtful.push((number(row), ways));
            }
        }
    }

    /// Decides about the doubtful rows, or asks.
    fn settle(&mut self, column: PairedColumn, matches: &Matches, judgement: Option<Judgement>) {
        let mut rewritten: Option<Rewritten> = None;
        let mut is_asked = false;
        for &(row, ways) in &self.doubtful {
            let state = &mut self.rows[row as usize];
            let Some(judgement) = judgement else {
                *state = RowState::Changed;
                continue;
            };
            let agreed = ways.and(judgement.ways);
            if agreed.is_empty() {
                *state = RowState::Changed;
            } else if agreed == judgement.ways {
                *state = RowState::Rewritten.max(*state);
                let example = row;
                let known = rewritten.get_or_insert(Rewritten {
                    pair: column.pair,
                    rows: 0,
                    example,
                });
                known.rows += 1;
            } else if !is_asked && let Some(partner) = matches.partner(row as usize) {
                is_asked = true;
                let rows = [row, number(partner)];
                let rows_that_agree = |[a, b]: [usize; 2]| {
                    let doubtful = self.doubtful.iter();
                    doubtful.filter(|(_, ways)| ways.has(a, b)).count()
                };
                let question = judgement.question(column, rows, rows_that_agree);
                self.questions.push(question);
            }
        }
        self.rewritten.extend(rewritten);
    }

    fn compare_same_texts(
        &mut self,
        column: PairedColumn,
        matches: &Matches,
        way: [usize; 2],
        until: usize,
    ) {
        for row in self.row..until {
            let text = column.cell(Side::First, row);
            let is_other_value = |partner: usize| {
                column.cell(Side::Second, partner) == text
                    && Value::read(text).is_some_and(|value| {
                        value.is_unclear() && !value.ways(&value).has(way[0], way[1])
                    })
            };
            if matches.partner(row).is_some_and(is_other_value) {
                self.rows[row] = RowState::Changed;
            }
        }
    }
}
