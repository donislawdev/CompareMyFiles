//! The result for two lists.

use compare_engine::{Comparison, Items, Outcome, Repeated, Side, Table};

use super::causes::causes;
use super::near::near_keys;
use super::notes::{line, notes};
use super::{LISTED, count, example, visible};
use crate::args::{EXACT, GROUPS, Group, ITEMS};

/// The files on both sides of a sentence about one of them.
const LISTS: [&str; 2] = ["the first list", "the second list"];

pub fn lists(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    items: &Items,
    one_file: bool,
) -> String {
    let [first, second] = Side::BOTH.map(|side| size(outcome, items, side));
    let are_sheets = outcome.tables.iter().all(Table::is_sheet);
    let word = if are_sheets { "row" } else { "line" };
    let mut text = format!(
        "{} ({first})  {} ({second})\n\
         Compared as lists: every {word} is one item, also the first one, and the order does not \
         matter.\n\n\
         {} only in the first list   {} only in the second list   {} in both lists\n",
        names[0],
        names[1],
        items.only[0].len(),
        items.only[1].len(),
        items.both.len(),
    );
    for (group, title) in [
        (Group::First, "Only in the first list"),
        (Group::Second, "Only in the second list"),
    ] {
        some(&mut text, outcome, items, group, title);
    }
    repeated(&mut text, outcome, &items.repeated);
    for cause in causes(names, outcome) {
        line(&mut text, &cause);
    }
    let is_rewritten = outcome.ledger.rewritten > 0;
    if is_rewritten {
        let hint = format!("  To count these as different items, add {EXACT}");
        line(&mut text, &hint);
    }
    for near in near_keys(outcome) {
        line(&mut text, &near);
    }
    if !outcome.differs() {
        let how = if is_rewritten {
            ", some of them only written differently"
        } else {
            ""
        };
        line(&mut text, &format!("\nThe lists have the same items{how}."));
    } else if items.only.iter().all(Vec::is_empty) {
        line(
            &mut text,
            "\nThe lists have the same items, but not each of them the same number of times.",
        );
    }
    notes(&mut text, names, comparison, outcome, one_file);
    text
}

/// `6 items`, or `6 items, 5 different` when some of them repeat.
fn size(outcome: &Outcome, items: &Items, side: Side) -> String {
    let i = side.index();
    let blank = outcome.matches.without_key[i] as u64;
    let all = outcome.ledger.files[i].rows - blank;
    let different = (items.only[i].len() + items.both.len()) as u64;
    let size = count(all, "item", "items");
    if different == all {
        size
    } else {
        format!("{size}, {different} different")
    }
}

/// The first items of a group, and how to get all of them.
fn some(text: &mut String, outcome: &Outcome, items: &Items, group: Group, title: &str) {
    let all = of_group(outcome, items, group);
    if all.is_empty() {
        return;
    }
    line(text, &format!("\n{title}"));
    for item in all.iter().take(LISTED) {
        line(text, &format!("  '{}'", example::shorten(item, 0, false)));
    }
    hidden(text, all.len(), group);
}

fn hidden(text: &mut String, all: usize, group: Group) {
    let hidden = all.saturating_sub(LISTED);
    let name = GROUPS.iter().find(|(_, other)| *other == group);
    if let Some((name, _)) = name.filter(|_| hidden > 0) {
        line(
            text,
            &format!(
                "  and {hidden} more. To get all of them, one in each line, add {ITEMS} {name}"
            ),
        );
    }
}

fn repeated(text: &mut String, outcome: &Outcome, items: &[Repeated]) {
    if items.is_empty() {
        return;
    }
    line(text, "\nRepeated");
    for item in items.iter().take(LISTED) {
        let [first, second] = [0, 1].map(|side| match item.times[side] {
            0 => format!("not in {}", LISTS[side]),
            1 => format!("once in {}", LISTS[side]),
            times => format!("{times} times in {}", LISTS[side]),
        });
        let written = if item.is_rewritten {
            ", not always written the same way"
        } else {
            ""
        };
        let name = example::shorten(text_of(outcome, item.rows), 0, false);
        line(text, &format!("  '{name}': {first}, {second}{written}"));
    }
    hidden(text, items.len(), Group::Repeated);
}

/// How an item is written where it stands first.
fn text_of(outcome: &Outcome, rows: [Option<u32>; 2]) -> &str {
    let on_a_list = Side::BOTH
        .into_iter()
        .find_map(|side| rows[side.index()].map(|row| (side, row)));
    on_a_list.map_or("", |(side, row)| {
        let table = &outcome.tables[side.index()];
        let column = outcome.plan.key.first();
        column.map_or("", |pair| table.text(pair.of(side), row as usize))
    })
}

fn of_group<'a>(outcome: &'a Outcome, items: &Items, group: Group) -> Vec<&'a str> {
    let only = |side: Side| {
        let rows = items.only[side.index()].iter();
        rows.map(|&row| Side::BOTH.map(|other| (other == side).then_some(row)))
            .collect()
    };
    let rows: Vec<[Option<u32>; 2]> = match group {
        Group::First => only(Side::First),
        Group::Second => only(Side::Second),
        Group::Both => items.both.iter().map(|rows| rows.map(Some)).collect(),
        Group::Repeated => items.repeated.iter().map(|item| item.rows).collect(),
    };
    rows.into_iter()
        .map(|rows| text_of(outcome, rows))
        .collect()
}

/// The items of one group and nothing else, one in each line. A person sees them the safe way,
/// and another program gets them as they are.
pub fn items(outcome: &Outcome, items: &Items, group: Group, is_for_a_person: bool) -> String {
    let mut text = String::new();
    for item in of_group(outcome, items, group) {
        if is_for_a_person {
            line(&mut text, &visible(item));
        } else if item.contains(['\n', '\r']) || item.starts_with('"') {
            // This is how such an item is read as one again.
            line(&mut text, &format!("\"{}\"", item.replace('"', "\"\"")));
        } else {
            line(&mut text, item);
        }
    }
    text
}
