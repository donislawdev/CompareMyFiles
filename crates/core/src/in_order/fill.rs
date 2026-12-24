//! Matching the rows of one gap in which no row is the same in both files.

use super::band::{Band, Found};
use super::gap::Gap;
use crate::{ColumnPair, Sides, Step};

/// How many rows each row is compared with at first, and how many times more the next time.
const WIDTH: usize = 64;
const WIDER: usize = 8;
/// Every comparison of two rows costs at least as much as so many cells, and one byte.
const CELLS_AT_LEAST: usize = 8;
/// To see whether two numbers are close takes so many times longer than whether they are the same.
const CLOSE: usize = 4;

pub struct Fill {
    gap: Gap,
    /// Cells of one comparison, and how many may still be compared.
    of_row: usize,
    work: usize,
    /// How wide the last band was, and how wide one with every way there is would be.
    width: usize,
    whole: usize,
    band: Option<Band>,
    best: Option<Found>,
}

pub struct Filled {
    pub gap: Gap,
    pub found: Found,
    /// Cells that were not compared after all.
    pub work: usize,
    /// Not every way was tried, and it left rows without a partner in both files.
    pub is_cut_short: bool,
}

impl Fill {
    /// `work` is how many cells may be compared. The least that makes sense is always done.
    pub fn new(sides: Sides, columns: &[ColumnPair], gap: Gap, work: usize) -> Self {
        let slower = sides.plan.allowed.distance.map_or(1, |_| CLOSE);
        let mut fill = Self {
            of_row: columns.len().max(CELLS_AT_LEAST) * slower,
            work,
            width: 0,
            whole: gap.longer_first()[1].1.len() + 1,
            band: None,
            best: None,
            gap,
        };
        let width = fill.affordable(WIDTH).max(3).min(fill.whole);
        fill.look(sides, columns, width);
        fill
    }

    /// Compares about this many cells.
    pub fn step(&mut self, sides: Sides, columns: &[ColumnPair], cells: usize) -> Step {
        let Some(mut band) = self.band.take() else {
            return Step::Done;
        };
        if band.step(sides, columns, cells) == Step::More {
            self.band = Some(band);
            return Step::More;
        }
        let found = band.finish();
        let is_better = self.best.as_ref().is_none_or(|b| found.score > b.score);
        if is_better {
            self.best = Some(found);
        }
        let width = self.affordable(self.width.saturating_mul(WIDER));
        let is_enough = !is_better && self.is_matched();
        // A band only a little wider than the last one would hardly find anything new.
        let is_wider = width == self.whole || width >= 2 * self.width;
        if self.width == self.whole || is_enough || !is_wider {
            return Step::Done;
        }
        self.look(sides, columns, width);
        Step::More
    }

    pub fn finish(self) -> Filled {
        Filled {
            is_cut_short: self.width < self.whole && !self.is_matched(),
            found: self.best.unwrap_or_default(),
            work: self.work,
            gap: self.gap,
        }
    }

    /// Whether every row of the shorter side has a partner.
    fn is_matched(&self) -> bool {
        let [first, second] = self.gap.lengths();
        let pairs = self.best.as_ref().map_or(0, |found| found.pairs.len());
        pairs == first.min(second)
    }

    fn look(&mut self, sides: Sides, columns: &[ColumnPair], width: usize) {
        self.width = width;
        let cells = self.cells_of_column().saturating_mul(width);
        self.work = self.work.saturating_sub(cells);
        self.band = Some(Band::new(sides, columns, &self.gap, width));
    }

    /// The widest band up to this width that the rest of the work allows.
    fn affordable(&self, width: usize) -> usize {
        width
            .min(self.whole)
            .min(self.work / self.cells_of_column())
    }

    /// Cells compared for each place of a band.
    fn cells_of_column(&self) -> usize {
        let rows = self.gap.longer_first()[0].1.len();
        rows.saturating_mul(self.of_row).max(1)
    }
}
