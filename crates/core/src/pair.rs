//! The two files, and what belongs together in them.

/// One of the two files, in the order they were given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    First,
    Second,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::First, Self::Second];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
        }
    }

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// The same column in both files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnPair {
    pub first: usize,
    pub second: usize,
}

impl ColumnPair {
    #[must_use]
    pub const fn of(self, side: Side) -> usize {
        match side {
            Side::First => self.first,
            Side::Second => self.second,
        }
    }
}

/// How well a column leads from the rows of one file to those of the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyGuess {
    pub pair: ColumnPair,
    /// Rows it leads to exactly one row of the other file.
    pub partnered: usize,
    /// Rows looked at, in the file with fewer rows.
    pub looked_at: usize,
}
