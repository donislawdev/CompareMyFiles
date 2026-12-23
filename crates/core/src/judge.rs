//! How a column writes its numbers and dates, found out from all of its values.

use alloc::vec::Vec;

use crate::habit::Question;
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
        }
    }

    /// For the one who compares the rows. With `is_exact` nothing is read as a value.
    pub const fn given_pairs(is_exact: bool) -> Self {
        let profile = if is_exact {
            Profile::TEXT
        } else {
            Profile::NEW
        };
        Self {
            profiles: [profile; 2],
            is_given_pairs: true,
            ..Self::new(false)
        }
    }

    /// Takes different texts of one pair of rows, and returns the ways in which they are one
    /// value.
    pub fn add_pair(&mut self, first: &str, second: &str) -> Ways {
        if self.is_text() {
            return Ways::NONE;
        }
        let (one, other) = (Value::read(first), Value::read(second));
        self.profiles[0].add(first, one);
        self.profiles[1].add(second, other);
        let both = one.zip(other);
        let ways = both.map_or(Ways::NONE, |(one, other)| one.ways(&other));
        self.alike |= ways == Ways::ALIKE;
        ways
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
                    self.profiles[1].add(text, Value::read(text));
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
            return self.profiles[0].add(text, Value::read(text));
        };
        let other = column.cell(Side::Second, partner);
        if text != other {
            if !self.is_given_pairs {
                self.add_pair(text, other);
            }
            return;
        }
        let value = Value::read(text);
        for profile in &mut self.profiles {
            profile.add(text, value);
        }
        // A text with two meanings stands in both files. It would be a strange chance if they
        // were written differently.
        self.alike |= value.is_some_and(|value| value.is_unclear());
    }

    /// One of the columns holds codes, so nothing in them is a number or a date.
    fn is_text(&self) -> bool {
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
        Some(Judgement { kind, ways })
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
