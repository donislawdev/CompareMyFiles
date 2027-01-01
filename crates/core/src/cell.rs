//! One cell: its text, and what the file says about it.

use crate::Side;

/// What a file says a cell holds. Only a sheet says anything. In a text file a value is nothing but
/// signs, and whether they are a number shows only in their column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CellKind {
    /// The file does not say it.
    #[default]
    Written,
    Text,
    /// Written with a decimal point and nothing between the thousands, so it means one number.
    Number,
    /// A date, a time or both: `2026-04-03 10:00`.
    Date,
    /// `TRUE` or `FALSE`.
    Logical,
    /// Such as `#DIV/0!`.
    Error,
    /// The file does not have the result of this formula, so the text is the formula itself.
    Formula,
}

#[derive(Debug, Clone, Copy)]
pub struct Cell<'a> {
    pub text: &'a str,
    pub kind: CellKind,
}

impl<'a> Cell<'a> {
    /// A text that nothing more is known about.
    #[must_use]
    pub const fn written(text: &'a str) -> Self {
        Self {
            text,
            kind: CellKind::Written,
        }
    }

    /// Whether nothing but its own signs can say what it is. When such a text is no number and no
    /// date, it shows that its column holds codes or words. A cell that a sheet knows does not.
    pub(crate) const fn is_only_signs(self) -> bool {
        matches!(self.kind, CellKind::Written | CellKind::Text)
    }
}

/// The file in which a value is stored as a text, when the other one has it as a number, a date or
/// a logical value. In a sheet they look alike, and formulas do not find one by the other.
pub fn stored_as_text(cells: [Cell; 2]) -> Option<Side> {
    let is_value = |kind| matches!(kind, CellKind::Number | CellKind::Date | CellKind::Logical);
    match cells.map(|cell| cell.kind) {
        [CellKind::Text, other] if is_value(other) => Some(Side::First),
        [other, CellKind::Text] if is_value(other) => Some(Side::Second),
        _ => None,
    }
}
