//! How a column writes its numbers and dates, found out from all of its values.

use alloc::vec::Vec;

use crate::allowed::Allowed;
use crate::habit::Question;
use crate::matches::number;
use crate::profile::Profile;
use crate::sample::{hash, hash_or_zero};
use crate::table::PairedColumn;
use crate::value::{Value, ValueKind, Ways, ways};
use crate::{Matches, Notation, Side, Step, Unclear};

/// The ways to read a pair of columns, all the values of both files considered.
#[derive(Debug, Clone, Copy)]
pub struct Judgement {
    pub kind: ValueKind,
    /// At least one. More than one when the values do not tell.
    pub ways: Ways,
    /// The most decimals of a number in each file, in both notations.
    pub decimals: [[i64; 2]; 2],
}

/// What two different texts of one pair of rows are.
#[derive(Debug, Clone, Copy)]
pub enum PairKind {
    /// At least one of them is neither a number nor a date.
    Texts,
    /// The ways in which they are the same value, and those in which they are close enough, at
    /// least one.
    Values { same: Ways, close: Ways },
    /// Two numbers, and one of them can be the other one with fewer digits.
    Shortened,
    /// Two values that are not the same in any way.
    Different,
}

impl Judgement {
    /// Whether these two texts are one value, whichever of the possible ways is the right one.
    pub fn is_same(&self, first: &str, second: &str) -> bool {
        let ways = if first == second {
            match Value::read(first) {
                Some(value) if value.is_unclear() => value.ways(&value),
                _ => return true,
            }
        } else {
            ways(first, second)
        };
        ways.and(self.ways) == self.ways
    }

    /// The question to ask about a column, with two rows that show why and the number of rows
    /// that agree in each way.
    pub fn question(
        &self,
        column: PairedColumn,
        rows: [u32; 2],
        agreeing: impl Fn([usize; 2]) -> usize,
    ) -> Question {
        let is_open = |side: Side| {
            let text = column.cell(side, rows[side.index()] as usize);
            self.ways.is_open(side) && Value::read(text).is_some_and(|value| value.is_unclear())
        };
        Question {
            unclear: Unclear {
                pair: column.pair,
                kind: self.kind,
                rows,
                open: Side::BOTH.map(is_open),
            },
            likely: self.ways.most(agreeing),
        }
    }
}

/// Finds out how a pair of columns is written. Every value of both is read once.
pub struct Judge {
    profiles: [Profile; 2],
    /// Rows without a partner in this file are next, and then those of the second one.
    side: Side,
    row: usize,
    /// There is a sign that both files are written the same way.
    alike: bool,
    /// The one who compares the rows gives the pairs that differ with `add_pair`.
    is_given_pairs: bool,
    /// Numbers that are close enough, and words that say nothing about the column.
    allowed: Allowed,
    /// The value that made its column a text, because it is not like the others.
    odd: Option<(Side, u32)>,
}

impl Judge {
    /// `alike` says that there is already a sign of both files being written the same way.
    pub const fn new(alike: bool) -> Self {
        Self {
            profiles: [Profile::NEW; 2],
            side: Side::First,
            row: 0,
            alike,
            is_given_pairs: false,
            allowed: Allowed::NONE,
            odd: None,
        }
    }

    /// For the one who compares the rows.
    pub fn given_pairs(allowed: Allowed) -> Self {
        let mut judge = Self::new(false);
        judge.is_given_pairs = true;
        judge.allowed = allowed;
        judge
    }

    /// Takes different texts of one pair of rows, and says what they are.
    pub fn add_pair(&mut self, rows: [usize; 2], first: &str, second: &str) -> PairKind {
        let one = self.add(Side::First, rows[0], first);
        let other = self.add(Side::Second, rows[1], second);
        let Some((one, other)) = one.zip(other) else {
            return PairKind::Texts;
        };
        let same = one.ways(&other);
        self.alike |= same == Ways::ALIKE;
        let distance = self.allowed.distance;
        let near = distance.map(|distance| one.near(&other, distance.0));
        let close = same.or(near.unwrap_or(Ways::NONE));
        if !close.is_empty() {
            PairKind::Values { same, close }
        } else if one.may_be_shortened(&other) {
            PairKind::Shortened
        } else {
            PairKind::Different
        }
    }

    /// Reads a text of the column, and learns from it unless the person says that it is a word
    /// for an empty cell.
    fn add(&mut self, side: Side, row: usize, text: &str) -> Option<Value> {
        if self.allowed.is_empty_word(text) {
            return None;
        }
        let value = Value::read(text);
        self.learn(side, row, text, value);
        value
    }

    fn learn(&mut self, side: Side, row: usize, text: &str, value: Option<Value>) {
        if !self.is_text() {
            self.profiles[side.index()].add(text, value);
            self.odd = self.is_text().then(|| (side, number(row)));
        }
    }

    /// The value that shows that this column holds codes or words, when one was seen.
    pub const fn odd(&self) -> Option<(Side, u32)> {
        self.odd
    }

    /// Looks at about this many cells.
    pub fn step(&mut self, column: PairedColumn, matches: &Matches, cells: usize) -> Step {
        let alone = matches.alone(Side::Second);
        let rows = match self.side {
            Side::First => column.rows(Side::First),
            Side::Second => alone.len(),
        };
        let from = self.row;
        self.row = rows.min(from.saturating_add(cells));
        match self.side {
            Side::First => {
                for row in from..self.row {
                    self.add_row(column, row, matches.partner(row));
                    if self.is_text() {
                        return Step::Done;
                    }
                }
            }
            Side::Second => {
                for &row in &alone[from..self.row] {
                    let text = column.cell(Side::Second, row as usize);
                    self.add(Side::Second, row as usize, text);
                }
            }
        }
        match (self.row == rows, self.side) {
            (true, Side::Second) => Step::Done,
            (true, Side::First) => {
                (self.side, self.row) = (Side::Second, 0);
                Step::More
            }
            (false, _) => Step::More,
        }
    }

    fn add_row(&mut self, column: PairedColumn, row: usize, partner: Option<usize>) {
        let text = column.cell(Side::First, row);
        let Some(partner) = partner else {
            self.add(Side::First, row, text);
            return;
        };
        let other = column.cell(Side::Second, partner);
        if text != other {
            if !self.is_given_pairs {
                self.add_pair([row, partner], text, other);
            }
            return;
        }
        if self.allowed.is_empty_word(text) {
            return;
        }
        let value = Value::read(text);
        self.learn(Side::First, row, text, value);
        self.learn(Side::Second, partner, text, value);
        // A text with two meanings stands in both files. It would be a strange chance if they
        // were written differently.
        self.alike |= value.is_some_and(|value| value.is_unclear());
    }

    /// One of the columns holds codes, so nothing in them is a number or a date.
    pub fn is_text(&self) -> bool {
        self.profiles.iter().any(Profile::is_text)
    }

    /// Nothing when at least one of the columns holds codes or words, or when they hold
    /// different things.
    pub fn finish(self, notation: &Notation) -> Option<Judgement> {
        let (kind, mut ways) = self.ways()?;
        for side in Side::BOTH {
            let Some(said) = notation.said(kind, side).filter(|_| ways.is_open(side)) else {
                continue;
            };
            ways = ways.with(side, said);
        }
        let alike = ways.and(Ways::ALIKE);
        if self.alike && !alike.is_empty() {
            ways = alike;
        }
        let decimals = [self.profiles[0].decimals, self.profiles[1].decimals];
        Some(Judgement {
            kind,
            ways,
            decimals,
        })
    }

    fn ways(&self) -> Option<(ValueKind, Ways)> {
        let [first, second] = &self.profiles;
        if let (Some(one), Some(other)) = (first.currency, second.currency)
            && one != other
        {
            return None;
        }
        [ValueKind::Number, ValueKind::Date]
            .into_iter()
            .find_map(|kind| {
                let (first, second) = (first.allows(kind), second.allows(kind));
                let ways = Ways::where_true(|a, b| first[a] && second[b]);
                (!ways.is_empty()).then_some((kind, ways))
            })
    }
}

/// A hash for each of these values of one column, the same for one value written in two ways.
/// Nothing when they are words or codes, or when they do not tell how they are written.
pub fn hashes_of_values(texts: &[&str]) -> Option<Vec<u64>> {
    let mut profile = Profile::NEW;
    let values: Vec<Option<Value>> = texts.iter().map(|text| Value::read(text)).collect();
    for (text, value) in texts.iter().zip(&values) {
        profile.add(text, *value);
    }
    let kind = values.iter().flatten().next()?.kind();
    let notation = match profile.allows(kind) {
        [true, false] => 0,
        [false, true] => 1,
        [true, true] if !values.iter().flatten().any(Value::is_unclear) => 0,
        _ => return None,
    };
    let hash_of = |(text, value): (&&str, &Option<Value>)| {
        let exact = value.and_then(|value| value.exact(notation));
        exact.map_or_else(|| hash_or_zero(text), |exact| hash(&exact).max(1))
    };
    Some(texts.iter().zip(&values).map(hash_of).collect())
}
