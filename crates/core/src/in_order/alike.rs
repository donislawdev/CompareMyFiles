//! How much two rows have in common.

use alloc::vec;
use alloc::vec::Vec;

use crate::allowed::Distance;
use crate::outline::values;
use crate::value::Value;
use crate::{Cell, ColumnPair, Plan, Side, Sides};

/// Some rows of one file, with everything that is needed to compare them many times.
pub struct Rows {
    columns: usize,
    /// What each cell means, and what it can mean as well when that is not clear.
    cells: [Vec<u64>; 2],
    /// Whether every cell of the row means only one thing.
    is_clear: Vec<bool>,
    /// Empty unless the person said how far apart two numbers can be.
    values: Vec<Option<Value>>,
    distance: Option<Distance>,
}

impl Rows {
    /// Room for so many rows.
    pub fn new(sides: Sides, columns: &[ColumnPair], rows: usize) -> Self {
        let distance = sides.plan.allowed.distance;
        let cells = rows * columns.len();
        Self {
            columns: columns.len(),
            cells: [vec![0; cells], vec![0; cells]],
            is_clear: vec![true; rows],
            values: vec![None; if distance.is_some() { cells } else { 0 }],
            distance,
        }
    }

    /// Puts a row of the file into this place.
    pub fn read(
        &mut self,
        place: usize,
        sides: Sides,
        columns: &[ColumnPair],
        (side, row): (Side, usize),
    ) {
        let table = sides.table(side);
        let from = place * self.columns;
        self.is_clear[place] = true;
        for (at, pair) in (from..).zip(columns) {
            let cell = table.cell(pair.of(side), row);
            let [one, other] = values(sides.plan, cell);
            (self.cells[0][at], self.cells[1][at]) = (one, other);
            self.is_clear[place] &= one == other;
            if self.distance.is_some() {
                self.values[at] = Value::read(cell);
            }
        }
    }

    /// The number of values that two rows have in common without the number of those that
    /// differ. When it is not below zero, at least half of the values are the same. Cells that
    /// are empty in both rows say nothing.
    pub fn score(&self, place: usize, others: &Self, place_of_other: usize) -> i32 {
        let cells = |rows: &Self, place| place * rows.columns..(place + 1) * rows.columns;
        let (here, there) = (cells(self, place), cells(others, place_of_other));
        if self.distance.is_some() || !self.is_clear[place] || !others.is_clear[place_of_other] {
            let places = here.zip(there);
            return places.map(|(at, to)| self.score_of(at, others, to)).sum();
        }
        let ([one, _], [other, _]) = (&self.cells, &others.cells);
        let mut score = 0;
        for (one, other) in one[here].iter().zip(&other[there]) {
            score += i32::from(one == other && *one != 0) - i32::from(one != other);
        }
        score
    }

    /// The same for one cell of each row, with a closer look.
    fn score_of(&self, at: usize, others: &Self, to: usize) -> i32 {
        let [one, other] = [&self.cells, &others.cells];
        let is_same = one.iter().any(|a| other.iter().any(|b| a[at] == b[to]));
        if is_same {
            return i32::from(one[0][at] != 0);
        }
        let is_near = self.distance.is_some_and(|distance| {
            let values = self.values[at].zip(others.values[to]);
            values.is_some_and(|(one, other)| !one.near(&other, distance.0).is_empty())
        });
        if is_near { 1 } else { -1 }
    }
}

/// What two cells of one column have to do with each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pair {
    BothEmpty,
    SameText,
    /// The same number, date or text written in another way, or two numbers that are close.
    SameValue,
    Different,
}

pub fn pair_of(plan: &Plan, one: Cell, other: Cell) -> Pair {
    let hashes = [one, other].map(|cell| values(plan, cell));
    if hashes == [[0; 2]; 2] {
        return Pair::BothEmpty;
    }
    if one.text == other.text {
        return Pair::SameText;
    }
    let is_near = || {
        let distance = plan.allowed.distance?;
        let (one, other) = (Value::read(one)?, Value::read(other)?);
        Some(!one.near(&other, distance.0).is_empty())
    };
    if hashes[0].iter().any(|hash| hashes[1].contains(hash)) || is_near() == Some(true) {
        Pair::SameValue
    } else {
        Pair::Different
    }
}

/// Whether two rows have at least half of their values in common.
pub fn are_alike(sides: Sides, columns: &[ColumnPair], [first, second]: [usize; 2]) -> bool {
    let (mut same, mut different) = (0, 0);
    for (place, pair) in columns.iter().enumerate() {
        let one = sides.first.cell(pair.first, first);
        let other = sides.second.cell(pair.second, second);
        match pair_of(sides.plan, one, other) {
            Pair::BothEmpty => {}
            Pair::SameText | Pair::SameValue => same += 1,
            Pair::Different => different += 1,
        }
        // Most often the first half of the columns is enough to know.
        let left = columns.len() - place - 1;
        if same >= different + left || different > same + left {
            break;
        }
    }
    same >= different
}
