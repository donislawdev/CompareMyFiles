//! The reasons why two texts differ, in words.

use compare_engine::{Allowed, Reason, Reasons};

use crate::args::{IGNORE_CASE, IGNORE_ZEROS};

/// The files in which a reason shows.
pub const fn place(shown: [bool; 2]) -> &'static str {
    match shown {
        [true, false] => "in the first file",
        [false, true] => "in the second file",
        _ => "in both files",
    }
}

pub fn why(reason: Reason, shown: [bool; 2]) -> String {
    let place = place(shown);
    let is_in_both = shown[0] == shown[1];
    match reason {
        Reason::EdgeSpace => format!("a space before or after the value {place}"),
        Reason::DoubleSpace => format!("more than one space in a row {place}"),
        Reason::SpecialSpace => format!("a tab or a special space {place}"),
        Reason::LineBreak if is_in_both => "another kind of line break".to_owned(),
        Reason::LineBreak => format!("a line break {place}"),
        Reason::Invisible => format!("an invisible character {place}"),
        Reason::Composition => "letters with accents stored in another way".to_owned(),
        Reason::Typography => "another quotation mark, apostrophe or dash".to_owned(),
        Reason::Number => "the same number written in another way".to_owned(),
        Reason::Date => "the same date or time written in another way".to_owned(),
        Reason::Logical => "the same logical value written in another way".to_owned(),
        Reason::StoredAsText => format!("a value stored as text {place}"),
        Reason::Tolerance => "a difference within the tolerance".to_owned(),
        Reason::Case => "a difference in capital letters".to_owned(),
        Reason::EmptyWord if is_in_both => "two words that mean an empty cell".to_owned(),
        Reason::EmptyWord => format!("a word that means an empty cell {place}"),
        Reason::LeadingZeros if is_in_both => "more or fewer zeros at the start".to_owned(),
        Reason::LeadingZeros => format!("zeros at the start only {place}"),
        Reason::Lookalike if is_in_both => {
            "letters of different alphabets that look the same".to_owned()
        }
        Reason::Lookalike => {
            format!("a Cyrillic or Greek letter that looks like a Latin one {place}")
        }
        Reason::Rounded => format!("rounded {place}"),
        Reason::LostDigits => format!("the last digits became zeros {place}"),
        Reason::CutOff => format!("cut off {place}"),
        Reason::Damaged if is_in_both => {
            "letters damaged by the wrong encoding in one of the files".to_owned()
        }
        Reason::Damaged => format!("letters damaged by the wrong encoding {place}"),
        Reason::Currency => "the same number in another currency".to_owned(),
        Reason::AsText => "the same number or date written in another way".to_owned(),
        Reason::SameText => "the same text, but another value, because the files write their \
                             numbers or dates in different ways"
            .to_owned(),
        Reason::Missing => format!("no value {place}"),
        Reason::Other => "another value".to_owned(),
    }
}

/// Whether an example has to show characters as numbers, because nobody can see the difference.
pub fn are_hard_to_see(reasons: Reasons) -> bool {
    let hard = [
        Reason::SpecialSpace,
        Reason::Invisible,
        Reason::Composition,
        Reason::Lookalike,
    ];
    hard.into_iter().any(|reason| reasons.has(reason))
}

/// What makes a difference for these reasons not count.
pub struct Ignoring {
    /// What is ignored then, in words.
    pub what: String,
    pub options: String,
}

/// Nothing when there is a reason that no option switches off.
pub fn ignoring(reasons: Reasons, allowed: &Allowed) -> Option<Ignoring> {
    let (mut what, mut options) = (Vec::new(), Vec::new());
    for (reason, _) in reasons.iter() {
        match reason {
            Reason::Case if allowed.case => {}
            Reason::LeadingZeros if allowed.zeros => {}
            Reason::Case => {
                what.push("capital letters");
                options.push(IGNORE_CASE);
            }
            Reason::LeadingZeros => {
                what.push("zeros at the start");
                options.push(IGNORE_ZEROS);
            }
            other if other.is_writing() => {}
            _ => return None,
        }
    }
    (!options.is_empty()).then(|| Ignoring {
        what: what.join(" and "),
        options: options.join(" "),
    })
}
