//! Why the values differ, one line for each cause.

use compare_engine::{Cause, Detail, Outcome, Reason, RowState, Table};

use super::why::{self, Ignoring};
use super::{command, count, example, line_word, names_of, rows, visible};

/// Causes shown in each of the two lists.
const SHOWN: usize = 10;

/// Two lists: what changed a value, and what only writes it in another way.
pub fn causes(names: &[String; 2], outcome: &Outcome) -> Vec<String> {
    let all = &outcome.differences.causes;
    let ledger = &outcome.ledger;
    let about = About {
        names,
        tables: outcome.tables.each_ref(),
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
        let texts = self.example(cause);
        let reasons = cause.reasons.iter();
        let why: Vec<String> = reasons
            .map(|(reason, shown)| self.why(cause, reason, shown))
            .collect();
        let place = if self.outcome.plan.is_list() {
            count(cause.rows, "item", "items")
        } else {
            let [column, _] = names_of(self.tables, cause.pair);
            format!("'{}' in {}", visible(column), rows(cause.rows))
        };
        let marks = why::are_hard_to_see(cause.reasons);
        let such_as = example::such_as(texts[0], texts[1], marks);
        format!("{place}: {}, {such_as}", why.join(" and "))
    }

    /// The two values of the first row with this cause.
    fn example(&self, cause: &Cause) -> [&str; 2] {
        let first = cause.example as usize;
        let second = self.outcome.matches.partner(first).unwrap_or_default();
        [
            self.tables[0].text(cause.pair.first, first),
            self.tables[1].text(cause.pair.second, second),
        ]
    }

    fn why(&self, cause: &Cause, reason: Reason, shown: [bool; 2]) -> String {
        match (reason, self.outcome.plan.allowed.distance) {
            (Reason::Tolerance, Some(distance)) => format!("a difference of {distance} or less"),
            (Reason::CutOff, _) => {
                let lengths = self.example(cause).map(|text| text.chars().count());
                let length = lengths[0].min(lengths[1]) as u64;
                let length = count(length, "character", "characters");
                format!("cut off after {length} {}", why::place(shown))
            }
            _ => why::why(reason, shown),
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
            "This was compared as text, because the column also has '{}' in {} {} of '{}'",
            example::shorten(table.text(cause.pair.of(side), row), 0, false),
            line_word(table),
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
        let Ignoring { what, options } = why::ignoring(cause.reasons, &self.outcome.plan.allowed)?;
        Some(format!("To ignore {what} in every column, add {options}"))
    }
}
