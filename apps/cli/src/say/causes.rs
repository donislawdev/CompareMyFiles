//! Why the values differ, one line for each cause.

use compare_engine::{Cause, Comparison, Detail, Outcome, Reason, RowState, Table};

use crate::args::IGNORE_CASE;

use super::{command, count, example, names_of, rows, visible};

/// Causes shown in each of the two lists.
const SHOWN: usize = 10;

/// Two lists: what changed a value, and what only writes it in another way.
pub fn causes(names: &[String; 2], comparison: &Comparison, outcome: &Outcome) -> Vec<String> {
    let all = &outcome.differences.causes;
    let ledger = &outcome.ledger;
    let about = About {
        names,
        tables: [&comparison.first.table, &comparison.second.table],
        outcome,
    };
    let mut lines = Vec::new();
    let mut is_sum = true;
    for (title, state, counted) in [
        ("What changed", RowState::Changed, ledger.changed),
        (
            "Only written differently",
            RowState::Rewritten,
            ledger.rewritten,
        ),
    ] {
        let of_state: Vec<&Cause> = all.iter().filter(|cause| cause.state == state).collect();
        if of_state.is_empty() {
            continue;
        }
        is_sum &= of_state.iter().map(|cause| cause.rows).sum::<u64>() == counted;
        lines.push(format!("\n{title}"));
        for cause in of_state.iter().take(SHOWN) {
            lines.push(format!("  {}", about.line(cause)));
            let hint = about.hint(cause).map(|hint| format!("    {hint}"));
            lines.extend(hint.filter(|hint| !lines.contains(hint)));
        }
        if let Some(hidden) = of_state.len().checked_sub(SHOWN + 1) {
            let more = count(hidden as u64 + 1, "more cause", "more causes");
            lines.push(format!("  and {more}"));
        }
    }
    if !is_sum {
        lines.push(
            "\nA row can have more than one cause, so these numbers can add up to more than the \
             ones above."
                .to_owned(),
        );
    }
    lines
}

struct About<'a> {
    names: &'a [String; 2],
    tables: [&'a Table; 2],
    outcome: &'a Outcome,
}

impl About<'_> {
    fn line(&self, cause: &Cause) -> String {
        let [column, _] = names_of(self.tables, cause.pair);
        let texts = self.example(cause);
        let reasons = cause.reasons.iter();
        let why: Vec<String> = reasons
            .map(|(reason, shown)| self.why(cause, reason, shown))
            .collect();
        let is_hard_to_see = [
            Reason::SpecialSpace,
            Reason::Invisible,
            Reason::Composition,
            Reason::Lookalike,
        ];
        let marks = is_hard_to_see.into_iter().any(|r| cause.reasons.has(r));
        format!(
            "'{}' in {}: {}, {}",
            visible(column),
            rows(cause.rows),
            why.join(" and "),
            example::such_as(texts[0], texts[1], marks),
        )
    }

    /// The two values of the first row with this cause.
    fn example(&self, cause: &Cause) -> [&str; 2] {
        let first = cause.example as usize;
        let second = self.outcome.matches.partner(first).unwrap_or_default();
        [
            self.tables[0].cell(cause.pair.first, first),
            self.tables[1].cell(cause.pair.second, second),
        ]
    }

    fn why(&self, cause: &Cause, reason: Reason, shown: [bool; 2]) -> String {
        let place = match shown {
            [true, false] => "in the first file",
            [false, true] => "in the second file",
            _ => "in both files",
        };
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
            Reason::Date => "the same date written in another way".to_owned(),
            Reason::Tolerance => self.outcome.plan.allowed.distance.map_or_else(
                || "a difference within the tolerance".to_owned(),
                |distance| format!("a difference of {distance} or less"),
            ),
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
            Reason::CutOff => {
                let lengths = self.example(cause).map(|text| text.chars().count());
                let length = lengths[0].min(lengths[1]) as u64;
                format!(
                    "cut off after {} {place}",
                    count(length, "character", "characters")
                )
            }
            Reason::Damaged => {
                let place = if is_in_both {
                    "in one of the files"
                } else {
                    place
                };
                format!("letters damaged by the wrong encoding {place}")
            }
            Reason::Currency => "the same number in another currency".to_owned(),
            Reason::AsText => "the same number or date written in another way".to_owned(),
            Reason::SameText => "the same text, but another value, because the files write their \
                                 numbers or dates in different ways"
                .to_owned(),
            Reason::Missing => format!("no value {place}"),
            Reason::Other => "another value".to_owned(),
        }
    }

    /// Why a number was compared as text: one value of its column is something else.
    fn as_text(&self, cause: &Cause) -> String {
        let Detail::Odd(side, row) = cause.detail else {
            return "This was compared as text, because the values of this column are not all of \
                    one kind"
                .to_owned();
        };
        let (table, row) = (self.tables[side.index()], row as usize);
        format!(
            "This was compared as text, because the column also has '{}' in line {} of '{}'",
            example::shorten(table.cell(cause.pair.of(side), row), 0, false),
            table.line(row),
            self.names[side.index()]
        )
    }

    /// What explains the cause further, or the option with which it is no difference.
    fn hint(&self, cause: &Cause) -> Option<String> {
        if cause.reasons.has(Reason::AsText) {
            return Some(self.as_text(cause));
        }
        if cause.state == RowState::Rewritten || self.outcome.plan.notation.exact {
            return None;
        }
        if let Detail::Distance(distance) = cause.detail {
            let option = command::tolerance(distance);
            return Some(format!(
                "To count numbers this close as the same in every column, add {option}"
            ));
        }
        let mut reasons = cause.reasons.iter();
        if let Some((_, shown)) = reasons.find(|(reason, _)| *reason == Reason::EmptyWord) {
            let words = self.example(cause).into_iter().zip(shown);
            let words = words.filter_map(|(word, is_shown)| is_shown.then_some(word.trim()));
            let option = command::empty_words(words);
            return Some(format!(
                "To count this as an empty cell in every column, add {option}"
            ));
        }
        let is_case = |reason: Reason| reason.is_writing() || reason == Reason::Case;
        let is_only_case = cause.reasons.iter().all(|(reason, _)| is_case(reason));
        is_only_case
            .then(|| format!("To ignore capital letters in every column, add {IGNORE_CASE}"))
    }
}
