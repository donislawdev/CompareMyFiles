//! Why two values differ. A reason is named only when it was checked.

use crate::Side;

/// Everything the program can say about a pair of different values, in the order in which it is
/// tried. A new one needs its place here, a check, and one sentence in the console and window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// A space before or after the value.
    EdgeSpace,
    /// More than one space in a row.
    DoubleSpace,
    /// A tab, or a space that does not break the line.
    SpecialSpace,
    LineBreak,
    /// A character nobody sees.
    Invisible,
    /// The same letter stored in another way: `a` with an accent of its own.
    Composition,
    /// Another quotation mark, apostrophe or dash.
    Typography,
    Number,
    /// The same date, time or both.
    Date,
    /// `TRUE` of a sheet and the word for it in another language or with small letters.
    Logical,
    /// A number, a date or a logical value that is a text in the other sheet.
    StoredAsText,
    /// Numbers no further apart than the person allows.
    Tolerance,
    // From here on the value is another one.
    Case,
    /// A word such as `NULL` for an empty cell.
    EmptyWord,
    /// `007` and `7`.
    LeadingZeros,
    /// A letter of another alphabet that looks the same.
    Lookalike,
    /// A number with fewer decimals than in the other file.
    Rounded,
    /// The last digits of a long number became zeros.
    LostDigits,
    /// The end of the text is missing, and every such text has the same length.
    CutOff,
    /// Letters saved or read in the wrong encoding.
    Damaged,
    /// The same number in another currency.
    Currency,
    /// The same number or date in a column that holds other things too.
    AsText,
    /// One text that is another value in each file.
    SameText,
    /// No value in one of the files.
    Missing,
    /// Nothing explains it, so the value simply is another one.
    Other,
}

impl Reason {
    const ALL: [Self; 25] = [
        Self::EdgeSpace,
        Self::DoubleSpace,
        Self::SpecialSpace,
        Self::LineBreak,
        Self::Invisible,
        Self::Composition,
        Self::Typography,
        Self::Number,
        Self::Date,
        Self::Logical,
        Self::StoredAsText,
        Self::Tolerance,
        Self::Case,
        Self::EmptyWord,
        Self::LeadingZeros,
        Self::Lookalike,
        Self::Rounded,
        Self::LostDigits,
        Self::CutOff,
        Self::Damaged,
        Self::Currency,
        Self::AsText,
        Self::SameText,
        Self::Missing,
        Self::Other,
    ];

    /// Whether it is only another way to write the same value.
    #[must_use]
    pub const fn is_writing(self) -> bool {
        ReasonSet::WRITING.has(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ReasonSet(u32);

impl ReasonSet {
    pub const EMPTY: Self = Self(0);
    pub const ALL: Self = Self(u32::MAX);
    /// Another way to write the same value.
    pub const WRITING: Self = Self(Self::of(Reason::Case).0 - 1);

    pub const fn of(reason: Reason) -> Self {
        Self(1 << reason as u32)
    }

    pub const fn has(self, reason: Reason) -> bool {
        self.0 & Self::of(reason).0 != 0
    }

    pub const fn without(self, reason: Reason) -> Self {
        Self(self.0 & !Self::of(reason).0)
    }

    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Adds the reason when it is there.
    pub fn add(&mut self, reason: Reason, is_there: bool) {
        self.0 |= u32::from(is_there) << reason as u32;
    }

    pub fn iter(self) -> impl DoubleEndedIterator<Item = Reason> {
        Reason::ALL.into_iter().filter(move |&r| self.has(r))
    }
}

/// All reasons that are needed together to explain why two values differ, and none that is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Reasons {
    /// Those that show in the first and in the second file.
    shown: [ReasonSet; 2],
}

impl Reasons {
    pub(crate) const fn in_both(reason: Reason) -> Self {
        let set = ReasonSet::of(reason);
        Self { shown: [set, set] }
    }

    pub(crate) fn in_one(reason: Reason, side: Side) -> Self {
        let mut shown = [ReasonSet::EMPTY; 2];
        shown[side.index()] = ReasonSet::of(reason);
        Self { shown }
    }

    pub(crate) fn shown_in(reason: Reason, files: [bool; 2]) -> Self {
        let set = |is_there| {
            let mut set = ReasonSet::EMPTY;
            set.add(reason, is_there);
            set
        };
        Self {
            shown: files.map(set),
        }
    }

    pub(crate) fn new(set: ReasonSet, shown: [ReasonSet; 2]) -> Self {
        Self {
            shown: shown.map(|there| there.and(set)),
        }
    }

    pub(crate) const fn all(self) -> ReasonSet {
        self.shown[0].or(self.shown[1])
    }

    /// Whether every reason is one of these.
    pub(crate) fn is_only(self, set: ReasonSet) -> bool {
        self.all().and(set) == self.all()
    }

    pub(crate) const fn or(self, other: Self) -> Self {
        let [first, second] = self.shown;
        Self {
            shown: [first.or(other.shown[0]), second.or(other.shown[1])],
        }
    }

    /// Each reason, and whether it shows in the first and in the second file.
    pub fn iter(self) -> impl Iterator<Item = (Reason, [bool; 2])> {
        let shown = move |reason| (reason, self.shown.map(|set| set.has(reason)));
        self.all().iter().map(shown)
    }

    #[must_use]
    pub const fn has(self, reason: Reason) -> bool {
        self.all().has(reason)
    }

    pub(crate) const fn shows(self, reason: Reason, side: Side) -> bool {
        self.shown[side.index()].has(reason)
    }
}
