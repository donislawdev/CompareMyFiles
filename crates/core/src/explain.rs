//! Finding the reason why one pair of values differs, with what is known about its column.

use alloc::boxed::Box;

use crate::allowed::{Allowed, Distance};
use crate::cell::stored_as_text;
use crate::damage::Damage;
use crate::differences::{Detail, Found, RowState};
use crate::empty_word::{is_blank, is_empty_word};
use crate::fold;
use crate::judge::Judgement;
use crate::letters::visible;
use crate::longest::{Length, length};
use crate::reason::{Reason, ReasonSet, Reasons};
use crate::value::{Value, ValueKind, Ways};
use crate::{Cell, Notation, Side, logical};

/// A pair of values that only the whole column can explain.
#[derive(Clone, Copy)]
pub enum Doubt {
    /// One value in the ways of `same`, and close enough in those of `close`. When both cells
    /// are plain, there is nothing but the notation that can tell them apart.
    Value {
        same: Ways,
        close: Ways,
        is_plain: bool,
    },
    /// Two numbers, and one can be the other with fewer digits.
    Shortened,
    /// The other text begins with the one of this file.
    Cut {
        side: Side,
        /// How long the text of this file is.
        characters: u32,
        /// It ends inside a word of the other text.
        in_word: bool,
    },
}

/// What a whole column shows.
#[derive(Clone, Copy, Default)]
pub struct Facts {
    pub judgement: Option<Judgement>,
    /// The value that made the column a text.
    pub odd: Option<(Side, u32)>,
    /// After how many characters the texts of each file were cut off.
    pub cut_at: [Option<u32>; 2],
}

pub struct Explainer {
    exact: bool,
    allowed: Allowed,
    /// Made when the first text needs it.
    damage: Option<Box<Damage>>,
}

impl Explainer {
    pub const fn new(notation: &Notation, allowed: Allowed) -> Self {
        Self {
            exact: notation.exact,
            allowed,
            damage: None,
        }
    }

    /// Both are empty for the person who asked, whatever stands there.
    pub fn is_empty_in_both(&self, first: &str, second: &str) -> bool {
        !self.allowed.empty_words.is_empty() && self.is_empty(first) && self.is_empty(second)
    }

    fn is_empty(&self, text: &str) -> bool {
        is_blank(text) || self.allowed.is_empty_word(text)
    }

    /// What is reached with these reasons.
    pub fn found(&self, reasons: Reasons) -> Found {
        let is_writing = reasons.is_only(self.allowed.ignored());
        (reasons, self.state(is_writing))
    }

    /// The value simply is another one.
    pub fn unexplained(&self) -> Found {
        self.found(Reasons::in_both(Reason::Other))
    }

    /// The person said that both of these mean an empty cell.
    pub fn found_empty(&self, first: &str, second: &str) -> Found {
        let writing = fold::explain(first, second, ReasonSet::WRITING);
        let words = [first, second].map(|text| !is_blank(text));
        let reasons = writing.unwrap_or_else(|| Reasons::shown_in(Reason::EmptyWord, words));
        (reasons, self.state(true))
    }

    const fn state(&self, is_writing: bool) -> RowState {
        if is_writing && !self.exact {
            RowState::Rewritten
        } else {
            RowState::Changed
        }
    }

    /// The same text in two sheets, once as a value and once as a text.
    pub fn one_text(&self, cells: [Cell; 2]) -> Option<Found> {
        let side = stored_as_text(cells).filter(|_| !self.exact)?;
        Some(self.found(Reasons::in_one(Reason::StoredAsText, side)))
    }

    /// Looks for a reason that needs nothing but the two cells.
    pub fn texts(&mut self, cells: [Cell; 2]) -> Option<Found> {
        let texts = cells.map(|cell| cell.text);
        let [first, second] = texts;
        let blank = texts.map(|text| self.is_empty(text));
        for side in Side::BOTH {
            let other = side.other();
            if blank[side.index()] && !blank[other.index()] {
                let is_word = is_empty_word(texts[other.index()]);
                let word = Reasons::in_one(Reason::EmptyWord, other);
                let missing = Reasons::in_one(Reason::Missing, side);
                return Some(self.found(if is_word { word } else { missing }));
            }
        }
        if logical::is_same(cells) {
            return Some(self.found(one_value(cells, Reason::Logical)));
        }
        if let Some(reasons) = fold::explain(first, second, ReasonSet::ALL) {
            return Some(self.found(reasons));
        }
        if texts.into_iter().all(is_empty_word) {
            return Some(self.found(Reasons::in_both(Reason::EmptyWord)));
        }
        if first.is_ascii() && second.is_ascii() {
            return None;
        }
        let damage = self.damage.get_or_insert_with(|| Box::new(Damage::new()));
        let mut shown = [
            damage.is_damaged(second, first),
            damage.is_damaged(first, second),
        ];
        if shown == [true; 2] {
            // Each can come from the other one, and damage leaves signs in the place of letters.
            let letters = texts.map(|text| text.chars().filter(|c| c.is_alphabetic()).count());
            shown = [letters[0] <= letters[1], letters[1] <= letters[0]];
        }
        let is_damaged = shown.contains(&true);
        is_damaged.then(|| self.found(Reasons::shown_in(Reason::Damaged, shown)))
    }

    /// Decides about a doubt, or not, when it depends on how the column is read.
    /// `cells` gets the two values, which takes time in a large table and is not always needed.
    pub fn decide<'a>(
        &self,
        cells: impl Fn() -> [Cell<'a>; 2],
        doubt: Doubt,
        facts: &Facts,
    ) -> Option<Found> {
        let other = Reasons::in_both(Reason::Other);
        let reasons = match (doubt, &facts.judgement) {
            (
                Doubt::Cut {
                    side, characters, ..
                },
                _,
            ) => {
                let is_cut = facts.cut_at[side.index()] == Some(characters);
                let cut_off = Reasons::in_one(Reason::CutOff, side);
                if is_cut { cut_off } else { other }
            }
            (
                Doubt::Value {
                    same,
                    close,
                    is_plain,
                },
                Some(judgement),
            ) => {
                let agreed = |ways: Ways| ways.and(judgement.ways);
                if agreed(close) == judgement.ways {
                    let is_same = agreed(same) == judgement.ways;
                    let reason = reason_of(judgement.kind, is_same);
                    let reasons = if is_plain {
                        Reasons::in_both(reason)
                    } else {
                        one_value(cells(), reason)
                    };
                    return Some(self.found(reasons));
                }
                if agreed(close).is_empty() {
                    two_values(cells(), judgement)
                } else if self.exact {
                    other
                } else {
                    return None;
                }
            }
            (Doubt::Value { same, .. }, None) => {
                let cells = cells();
                let texts = cells.map(|cell| cell.text);
                if let Some(reasons) = fold::explain(texts[0], texts[1], ReasonSet::ALL) {
                    reasons
                } else if same.is_empty() {
                    other
                } else {
                    one_value_in_text(cells)
                }
            }
            (Doubt::Shortened, Some(judgement)) => two_values(cells(), judgement),
            (Doubt::Shortened, None) => other,
        };
        Some(self.found(reasons))
    }
}

impl Doubt {
    pub fn value(cells: [Cell; 2], same: Ways, close: Ways) -> Self {
        let is_plain =
            |cell: Cell| cell.text.is_ascii() && visible(cell.text).len() == cell.text.len();
        Self::Value {
            same,
            close,
            is_plain: cells.into_iter().all(is_plain) && stored_as_text(cells).is_none(),
        }
    }

    /// When one of two different texts is how the other one begins.
    pub fn cut(first: &str, second: &str) -> Option<Self> {
        let (side, begin, rest) = match second.strip_prefix(first) {
            Some(rest) => (Side::First, first, rest),
            None => (Side::Second, second, first.strip_prefix(second)?),
        };
        Some(Self::Cut {
            side,
            characters: length(begin),
            in_word: goes_on(begin, rest),
        })
    }

    pub const fn is_cut(&self) -> bool {
        matches!(self, Self::Cut { .. })
    }

    pub fn is_cut_in(&self, file: Side) -> bool {
        matches!(self, Self::Cut { side, .. } if *side == file)
    }

    /// Whether the two are one value when they are read this way.
    pub fn agrees(&self, first: usize, second: usize) -> bool {
        matches!(self, Self::Value { close, .. } if close.has(first, second))
    }
}

/// Whether a word or a number that ends the first text goes on in the second one.
fn goes_on(begin: &str, rest: &str) -> bool {
    let ends = begin.chars().next_back().zip(rest.chars().next());
    ends.is_some_and(|(before, after)| {
        before.is_alphabetic() && after.is_alphabetic() || before.is_numeric() && after.is_numeric()
    })
}

/// After how many characters the texts of each file were cut off, if they were.
///
/// The longest text alone shows nothing. In a column of codes with two letters every text is the
/// longest one, and `AR` next to `AR (new)` got something added. So most of the texts that are so
/// long have to be the beginning of another one, and one of them has to end inside a word.
pub fn cut_at<'a>(
    longest: [Length; 2],
    doubts: impl Iterator<Item = &'a Doubt>,
) -> [Option<u32>; 2] {
    let mut cuts = [0_u32; 2];
    let mut is_in_word = [false; 2];
    for doubt in doubts {
        if let Doubt::Cut {
            side,
            characters,
            in_word,
        } = doubt
            && *characters == longest[side.index()].characters
        {
            cuts[side.index()] += 1;
            is_in_word[side.index()] |= in_word;
        }
    }
    Side::BOTH.map(|side| {
        let Length { characters, texts } = longest[side.index()];
        let is_most = cuts[side.index()] > texts / 2;
        (is_most && is_in_word[side.index()]).then_some(characters)
    })
}

impl Facts {
    /// What a person needs to know besides these reasons.
    pub fn detail(&self, reasons: Reasons) -> Detail {
        if reasons.has(Reason::AsText)
            && let Some((side, row)) = self.odd
        {
            return Detail::Odd(side, row);
        }
        let Some(judgement) = self.judgement.filter(|_| reasons.has(Reason::Rounded)) else {
            return Detail::None;
        };
        let side = if reasons.shows(Reason::Rounded, Side::First) {
            Side::First
        } else {
            Side::Second
        };
        let decimals = judgement.decimals[side.index()];
        let mut ways = judgement.ways.all().map(|way| decimals[way[side.index()]]);
        let most = ways.next().unwrap_or_default();
        // Where two ways are left that matter, a distance alone would only bring a question.
        if judgement.ways.is_open(side.other()) || ways.any(|decimals| decimals != most) {
            return Detail::None;
        }
        Detail::Distance(Distance::of_rounding(most))
    }
}

fn writing(texts: [&str; 2]) -> Option<Reasons> {
    fold::explain(texts[0], texts[1], ReasonSet::WRITING)
}

/// Why two cells are one value: what shows in their texts, what the sheets say about them, or
/// `reason` when there is nothing else.
fn one_value(cells: [Cell; 2], reason: Reason) -> Reasons {
    let reason_alone = Reasons::in_both(reason);
    let stored = stored_as_text(cells).map(|side| Reasons::in_one(Reason::StoredAsText, side));
    match (writing(cells.map(|cell| cell.text)), stored) {
        (Some(writing), Some(stored)) => writing.or(stored),
        (Some(reasons), None) => reasons,
        (None, Some(stored)) if reason == Reason::Tolerance => reason_alone.or(stored),
        (None, Some(stored)) => stored,
        (None, None) => reason_alone,
    }
}

/// The name for one value in a column of numbers or dates. `is_same` says that the two are not only
/// close enough.
const fn reason_of(kind: ValueKind, is_same: bool) -> Reason {
    match kind {
        _ if !is_same => Reason::Tolerance,
        ValueKind::Number => Reason::Number,
        ValueKind::Date => Reason::Date,
    }
}

/// Two cells that are different values in a column of numbers or dates.
fn two_values(cells: [Cell; 2], judgement: &Judgement) -> Reasons {
    let texts = cells.map(|cell| cell.text);
    if texts[0] == texts[1] || writing(texts).is_some() {
        return Reasons::in_both(Reason::SameText);
    }
    let values = cells.map(Value::read);
    let [Some(one), Some(other)] = values else {
        return Reasons::in_both(Reason::Other);
    };
    for (side, short, long) in [(Side::First, one, other), (Side::Second, other, one)] {
        let most = judgement.decimals[side.index()];
        // Digits that agree so well show by themselves which way is the right one.
        let in_some_way = |is_true: &dyn Fn(usize, usize) -> bool| {
            let mut ways = judgement.ways.all();
            ways.any(|way| is_true(way[side.index()], way[side.other().index()]))
        };
        if in_some_way(&|a, b| long.is_rounded(b, &short, a, most[a])) {
            return Reasons::in_one(Reason::Rounded, side);
        }
        if in_some_way(&|a, b| long.is_cut(b, &short, a)) {
            return Reasons::in_one(Reason::LostDigits, side);
        }
    }
    Reasons::in_both(Reason::Other)
}

/// The same number or date in a column that is compared as text.
fn one_value_in_text(cells: [Cell; 2]) -> Reasons {
    let currencies = cells.map(|cell| Value::read(cell).and_then(|value| value.currency()));
    let reason = match currencies {
        [Some(one), Some(other)] if one != other => Reason::Currency,
        _ => Reason::AsText,
    };
    Reasons::in_both(reason)
}
