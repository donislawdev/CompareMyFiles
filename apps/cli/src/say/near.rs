//! Rows left without a partner although their keys are almost the same.

use compare_engine::{NearKey, Outcome, Side};

use super::{count, example, rows, why};

/// Lines shown at most.
const SHOWN: usize = 5;

pub fn near_keys(outcome: &Outcome) -> Vec<String> {
    let is_list = outcome.plan.is_list();
    let all = &outcome.near_keys;
    if all.is_empty() {
        return Vec::new();
    }
    let (title, advice) = if is_list {
        ("Almost the same items", "To count them as one item")
    } else {
        (
            "Not matched, because their keys are only almost the same",
            "To match such rows",
        )
    };
    let mut lines = vec![format!("\n{title}")];
    for near in all.iter().take(SHOWN) {
        let number = if is_list {
            count(near.rows, "item", "items")
        } else {
            rows(near.rows)
        };
        let reasons = near.reasons.iter();
        let why: Vec<String> = reasons.map(|(why, shown)| why::why(why, shown)).collect();
        let [first, second] = keys(outcome, near);
        let marks = why::are_hard_to_see(near.reasons);
        let such_as = example::such_as(&first, &second, marks);
        lines.push(format!("  {number}: {}, {such_as}", why.join(" and ")));
        let options = why::ignoring(near.reasons, &outcome.plan.allowed);
        let hint = options.map(|with| format!("    {advice}, add {}", with.options));
        lines.extend(hint.filter(|hint| !lines.contains(hint)));
    }
    if let Some(hidden) = all.len().checked_sub(SHOWN + 1) {
        let more = count(hidden as u64 + 1, "more reason", "more reasons");
        lines.push(format!("  and {more}"));
    }
    lines
}

/// The keys of the two rows that show it, all columns of the key together.
fn keys(outcome: &Outcome, near: &NearKey) -> [String; 2] {
    Side::BOTH.map(|side| {
        let row = near.example[side.index()] as usize;
        let table = &outcome.tables[side.index()];
        let key = outcome.plan.key.iter();
        let cells: Vec<&str> = key.map(|pair| table.cell(pair.of(side), row)).collect();
        cells.join(", ")
    })
}
