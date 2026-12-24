//! The result of a comparison.

use compare_engine::{ColumnPair, Comparison, MatchedBy, Outcome, Table, is_same_name};

use crate::args::{EXACT, KEY};

use super::causes::causes;
use super::lists::lists;
use super::near::near_keys;
use super::notes::{line, notes};
use super::{FILES, command, count, list, names_of, rows, visible};

pub fn result(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) -> String {
    if let Some(items) = &outcome.items {
        return lists(names, comparison, outcome, items, one_file);
    }
    let ledger = &outcome.ledger;
    let tables = outcome.tables.each_ref();
    let [first, second] = ledger.files;
    let how = matched_by(tables, outcome);
    // Most files are written alike, and then there is no such group to explain.
    let rewritten = match ledger.rewritten {
        0 => String::new(),
        rows => format!("   {rows} written differently"),
    };
    let mut text = format!(
        "{} ({})  {} ({})\n{how}\n\n\
         {} changed{rewritten}   {} the same\n\
         {} only in the first file   {} only in the second file\n",
        names[0],
        rows(first.rows),
        names[1],
        rows(second.rows),
        ledger.changed,
        ledger.same,
        first.alone,
        second.alone,
    );
    let below = moved(outcome)
        .into_iter()
        .chain(only_in_one(outcome))
        .chain(left_out(outcome));
    below.for_each(|said| line(&mut text, &said));
    for renamed in &outcome.renamed {
        let [first, second] = names_of(tables, renamed.pair);
        let hint = format!(
            "'{}' and '{}' may be one column, with the same value in {} of {}. To compare them, \
             add {}",
            visible(first),
            visible(second),
            renamed.same,
            rows(renamed.rows),
            command::same_column(first, second),
        );
        line(&mut text, &hint);
    }
    let more = causes(names, outcome).into_iter().chain(near_keys(outcome));
    more.for_each(|cause| line(&mut text, &cause));
    if !outcome.differs() {
        let how = if ledger.rewritten > 0 {
            " in the values, only in the way they are written"
        } else {
            ""
        };
        line(&mut text, &format!("\nNo differences{how}."));
        if ledger.rewritten > 0 {
            line(
                &mut text,
                &format!("To count these as differences too, add {EXACT}"),
            );
        }
    }
    notes(&mut text, names, comparison, outcome, one_file);
    text
}

/// Rows that would look as if they were missing.
fn moved(outcome: &Outcome) -> Option<String> {
    let found = outcome.matches.in_order.filter(|found| found.moved > 0)?;
    Some(format!(
        "{}, but in another place, so both of these numbers count {}. To match rows wherever they \
         stand, use {KEY}.",
        count(
            found.moved,
            "row is in both files",
            "rows are in both files"
        ),
        if found.moved == 1 { "it" } else { "them" }
    ))
}

/// Columns that only one of the files has.
fn only_in_one(outcome: &Outcome) -> impl Iterator<Item = String> {
    let all = outcome.plan.alone.iter().zip(&outcome.tables).zip(FILES);
    let some = all.filter(|((alone, _), _)| !alone.is_empty());
    some.map(|((alone, table), file)| {
        let names = alone.iter().map(|&column| table.names()[column].as_str());
        format!("Columns only in the {file} file: {}", list(names))
    })
}

/// Columns the person did not want to compare. One name stands for the column of both files.
fn left_out(outcome: &Outcome) -> Option<String> {
    let [first, second] = [0, 1].map(|i| {
        let names = outcome.tables[i].names();
        let columns = outcome.plan.ignored[i].iter();
        columns
            .map(|&column| names[column].as_str())
            .collect::<Vec<_>>()
    });
    let is_new = |name: &&str| !first.iter().any(|other| is_same_name(name, other));
    let only_second = second.into_iter().filter(is_new).collect::<Vec<_>>();
    let all = [first.as_slice(), &only_second].concat();
    (!all.is_empty()).then(|| format!("Columns left out: {}", list(all.into_iter())))
}

/// The plan, before any number that depends on it.
fn matched_by(tables: [&Table; 2], outcome: &Outcome) -> String {
    let plan = &outcome.plan;
    let is_left_out = plan.ignored.iter().any(|columns| !columns.is_empty());
    let compared = match plan.compared.len() {
        0 if is_left_out => "No other column was compared.".to_owned(),
        0 => "No other column is in both files, so nothing else was compared.".to_owned(),
        columns => format!("Columns compared: {columns}."),
    };
    if outcome.matches.in_order.is_some() {
        return format!("Rows matched by: the order they stand in. {compared}");
    }
    if plan.key.is_empty() {
        return format!("Every row was matched with itself. {compared}");
    }
    let key: Vec<String> = plan
        .key
        .iter()
        .map(|pair| key_column(tables, *pair))
        .collect();
    let key = key.join(", ");
    let mut text = format!("Rows matched by: {key}. {compared}");
    if let [chosen] = plan.key[..]
        && plan.by == MatchedBy::ChosenKey
    {
        let option = command::key(names_of(tables, chosen)[0]);
        text +=
            &format!("\nThe program chose this key. To use the same one every time, add {option}");
    }
    text
}

fn key_column(tables: [&Table; 2], pair: ColumnPair) -> String {
    let [first, second] = names_of(tables, pair);
    let mut text = format!("'{}'", visible(first));
    if !is_same_name(first, second) {
        text += &format!(" (in the second file '{}')", visible(second));
    }
    text
}
