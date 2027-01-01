//! Comparing the values of the paired rows, column after column, because the values of a column
//! lie next to each other.
//!
//! The columns of the key come last, and only when keys that are not quite the same were matched.
//!
//! Most values are the same text, and that is all they cost. A pair that differs is explained at
//! once when the two texts are enough. The rest are doubts: they wait until the whole column
//! has shown how it writes its numbers, how many decimals it has and how long its texts are.

use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use crate::differences::{Causes, Found};
use crate::explain::{Doubt, Explainer, Facts, cut_at};
use crate::groups::number;
use crate::habit::Question;
use crate::judge::{Judge, Judgement, PairKind};
use crate::likeness::ColumnWays;
use crate::longest::Longest;
use crate::reason::{Reason, Reasons};
use crate::table::PairedColumn;
use crate::{ColumnPair, Differences, Matches, Plan, RowState, Side, Sides, Step};

pub struct Comparer {
    rows: Vec<RowState>,
    /// How each finished column was read.
    ways: ColumnWays,
    causes: Causes,
    questions: Vec<Question>,
    explainer: Explainer,
    row: usize,
    stage: Stage,
    doubts: Vec<(u32, Doubt)>,
}

enum Stage {
    Texts(Judge),
    Judging(Judge),
    Measuring(Facts, Longest),
    Settling(Facts),
    /// The files are written in different ways, so the same text can have two values.
    SameTexts(Facts, Judgement),
}

impl Comparer {
    #[must_use]
    pub fn new(sides: Sides) -> Self {
        let allowed = sides.plan.allowed.clone();
        Self {
            rows: vec![RowState::Same; sides.first.rows()],
            ways: Vec::new(),
            causes: Causes::default(),
            questions: Vec::new(),
            stage: first_stage(sides),
            explainer: Explainer::new(&sides.plan.notation, allowed),
            row: 0,
            doubts: Vec::new(),
        }
    }

    /// Compares about this many cells.
    pub fn step(&mut self, sides: Sides, matches: &Matches, cells: usize) -> Step {
        let Plan { key, compared, .. } = sides.plan;
        let tables = [sides.first, sides.second];
        // Two sheets can have the same key, once as a number and once as a text.
        let is_in_sheets = tables.iter().all(|table| table.is_sheet());
        let key = if matches.key.is_plain() && !is_in_sheets {
            &[]
        } else {
            &key[..]
        };
        // Each finished column has its place in `ways`.
        let Some(&pair) = compared.iter().chain(key).nth(self.ways.len()) else {
            return Step::Done;
        };
        let column = PairedColumn { tables, pair };
        let next = match mem::replace(&mut self.stage, first_stage(sides)) {
            Stage::Texts(mut judge) => {
                let until = self.rows.len().min(self.row.saturating_add(cells));
                self.compare_texts(column, matches, &mut judge, until);
                if self.goes_on(until, self.rows.len()) {
                    Some(Stage::Texts(judge))
                } else {
                    self.after_texts(pair, judge, sides.plan.notation.is_mixed())
                }
            }
            Stage::Judging(mut judge) => {
                if judge.step(column, matches, cells) == Step::More {
                    Some(Stage::Judging(judge))
                } else {
                    let odd = judge.odd();
                    Some(self.after_judging(Facts {
                        judgement: judge.finish(&sides.plan.notation),
                        odd,
                        ..Facts::default()
                    }))
                }
            }
            Stage::Measuring(mut facts, mut longest) => {
                if longest.step(column, cells) == Step::More {
                    Some(Stage::Measuring(facts, longest))
                } else {
                    let doubts = self.doubts.iter().map(|(_, doubt)| doubt);
                    facts.cut_at = cut_at(longest.finish(), doubts);
                    Some(Stage::Settling(facts))
                }
            }
            Stage::Settling(facts) => {
                let until = self.doubts.len().min(self.row.saturating_add(cells));
                self.settle(column, matches, &facts, until);
                if self.goes_on(until, self.doubts.len()) {
                    Some(Stage::Settling(facts))
                } else {
                    self.after_settling(pair, facts)
                }
            }
            Stage::SameTexts(facts, judgement) => {
                let until = self.rows.len().min(self.row.saturating_add(cells));
                self.compare_same_texts(column, matches, &judgement, until);
                if self.goes_on(until, self.rows.len()) {
                    Some(Stage::SameTexts(facts, judgement))
                } else {
                    self.end_column(pair, &facts);
                    None
                }
            }
        };
        if let Some(next) = next {
            self.stage = next;
        }
        Step::More
    }

    /// # Errors
    /// Every column where the result depends on how its values are read.
    pub fn finish(self) -> Result<Differences, Vec<Question>> {
        if self.questions.is_empty() {
            Ok(Differences {
                rows: self.rows,
                ways: self.ways,
                causes: self.causes.finish(),
            })
        } else {
            Err(self.questions)
        }
    }

    /// Whether this stage has more rows, and where it or the next one begins.
    const fn goes_on(&mut self, until: usize, rows: usize) -> bool {
        let is_more = until < rows;
        self.row = if is_more { until } else { 0 };
        is_more
    }

    fn after_texts(&mut self, pair: ColumnPair, judge: Judge, is_mixed: bool) -> Option<Stage> {
        if is_mixed || self.doubts.iter().any(|(_, doubt)| !doubt.is_cut()) {
            return Some(Stage::Judging(judge));
        }
        if self.doubts.is_empty() {
            self.end_column(pair, &Facts::default());
            return None;
        }
        Some(self.after_judging(Facts::default()))
    }

    fn after_judging(&self, facts: Facts) -> Stage {
        let cut = Side::BOTH.map(|side| self.doubts.iter().any(|(_, doubt)| doubt.is_cut_in(side)));
        if cut == [false; 2] {
            Stage::Settling(facts)
        } else {
            Stage::Measuring(facts, Longest::of(cut))
        }
    }

    fn after_settling(&mut self, pair: ColumnPair, facts: Facts) -> Option<Stage> {
        match facts.judgement {
            Some(judgement) if judgement.splits_texts() => Some(Stage::SameTexts(facts, judgement)),
            _ => {
                self.end_column(pair, &facts);
                None
            }
        }
    }

    fn end_column(&mut self, pair: ColumnPair, facts: &Facts) {
        self.causes
            .end_column(pair, |reasons| facts.detail(reasons));
        self.doubts.clear();
        self.row = 0;
        let way = facts.judgement.and_then(|found| found.ways.all().next());
        self.ways.push(way);
    }

    fn add(&mut self, row: usize, found: Found) {
        let state = &mut self.rows[row];
        *state = found.1.max(*state);
        self.causes.add(found, number(row));
    }

    fn compare_texts(
        &mut self,
        column: PairedColumn,
        matches: &Matches,
        judge: &mut Judge,
        until: usize,
    ) {
        let is_in_sheets = column.is_in_sheets();
        for row in self.row..until {
            let Some(partner) = matches.partner(row) else {
                continue;
            };
            let first = column.text(Side::First, row);
            let second = column.text(Side::Second, partner);
            if first == second && !is_in_sheets {
                continue;
            }
            let cells = [
                column.with_kind(Side::First, row, first),
                column.with_kind(Side::Second, partner, second),
            ];
            if first == second {
                if let Some(found) = self.explainer.one_text(cells) {
                    self.add(row, found);
                }
                continue;
            }
            if self.explainer.is_empty_in_both(first, second) {
                self.add(row, self.explainer.found_empty(first, second));
                continue;
            }
            let found = match judge.add_pair([row, partner], cells[0], cells[1]) {
                PairKind::Values { same, close } => Err(Doubt::value(cells, same, close)),
                PairKind::Shortened => Err(Doubt::Shortened),
                PairKind::Different => Ok(self.explainer.unexplained()),
                PairKind::Texts => match self.explainer.texts(cells) {
                    Some(found) => Ok(found),
                    None => {
                        let cut = Doubt::cut(first, second);
                        cut.map_or_else(|| Ok(self.explainer.unexplained()), Err)
                    }
                },
            };
            match found {
                Ok(found) => self.add(row, found),
                Err(doubt) => self.doubts.push((number(row), doubt)),
            }
        }
    }

    fn settle(&mut self, column: PairedColumn, matches: &Matches, facts: &Facts, until: usize) {
        for index in self.row..until {
            let (row, doubt) = self.doubts[index];
            let Some(partner) = matches.partner(row as usize) else {
                continue;
            };
            let rows = [row as usize, partner];
            let cells = || Side::BOTH.map(|side| column.cell(side, rows[side.index()]));
            match self.explainer.decide(cells, doubt, facts) {
                Some(found) => self.add(row as usize, found),
                None => self.ask(column, [row, number(partner)], facts),
            }
        }
    }

    /// Asks how the column is written, once for the whole column.
    fn ask(&mut self, column: PairedColumn, rows: [u32; 2], facts: &Facts) {
        let is_asked = |question: &Question| question.unclear.pair == column.pair;
        if self.questions.last().is_some_and(is_asked) {
            return;
        }
        let agreeing = |[a, b]: [usize; 2]| {
            let doubts = self.doubts.iter();
            doubts.filter(|(_, doubt)| doubt.agrees(a, b)).count()
        };
        let asked = facts
            .judgement
            .map(|found| found.question(column, rows, agreeing));
        self.questions.extend(asked);
    }

    fn compare_same_texts(
        &mut self,
        column: PairedColumn,
        matches: &Matches,
        judgement: &Judgement,
        until: usize,
    ) {
        for row in self.row..until {
            let cell = column.cell(Side::First, row);
            let is_other_value = |partner: usize| {
                let other = column.cell(Side::Second, partner);
                cell.text == other.text && judgement.is_split(cell, other)
            };
            if matches.partner(row).is_some_and(is_other_value) {
                let same_text = Reasons::in_both(Reason::SameText);
                self.add(row, self.explainer.found(same_text));
            }
        }
    }
}

fn first_stage(sides: Sides) -> Stage {
    Stage::Texts(Judge::given_pairs(sides.plan.allowed.clone()))
}
