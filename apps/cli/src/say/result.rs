//! The result of a comparison.

use compare_engine::{
    ColumnPair, Comparison, Layout, Lines, Note, Outcome, Side, Table, is_same_name,
};

use crate::args::EXACT;

use super::{FILES, command, count, list, partnered, rows, sign, visible};

/// Columns written differently that are shown with an example.
const EXAMPLES: usize = 10;

pub fn result(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) -> String {
    let Outcome { plan, ledger, .. } = outcome;
    let tables = [&comparison.first.table, &comparison.second.table];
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
    for (i, alone) in plan
        .alone
        .iter()
        .enumerate()
        .filter(|(_, alone)| !alone.is_empty())
    {
        let alone = list(
            alone
                .iter()
                .map(|&column| tables[i].names()[column].as_str()),
        );
        line(
            &mut text,
            &format!("Columns only in the {} file: {alone}", FILES[i]),
        );
    }
    rewritten_columns(tables, outcome)
        .iter()
        .for_each(|column| line(&mut text, column));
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
    let notes = notes(names, comparison, outcome, one_file);
    if !notes.is_empty() {
        line(&mut text, "\nNotes");
        notes
            .iter()
            .for_each(|note| line(&mut text, &format!("  {note}")));
    }
    text
}

/// Which columns write the same values in another way, each with an example.
fn rewritten_columns(tables: [&Table; 2], outcome: &Outcome) -> Vec<String> {
    let all = &outcome.differences.rewritten;
    let shown = all.iter().take(EXAMPLES).map(|column| {
        let [name, _] = names_of(tables, column.pair);
        let row = column.example as usize;
        let partner = outcome.matches.partner(row).unwrap_or_default();
        format!(
            "'{}' has the same value written differently in {}, such as '{}' and '{}'",
            visible(name),
            rows(column.rows),
            visible(tables[0].cell(column.pair.first, row)),
            visible(tables[1].cell(column.pair.second, partner)),
        )
    });
    let mut lines: Vec<String> = shown.collect();
    if let Some(hidden) = all.len().checked_sub(EXAMPLES + 1) {
        lines.push(format!(
            "The same goes for {}",
            count(hidden as u64 + 1, "more column", "more columns")
        ));
    }
    lines
}

/// The plan, before any number that depends on it.
fn matched_by(tables: [&Table; 2], outcome: &Outcome) -> String {
    let plan = &outcome.plan;
    let compared = match plan.compared.len() {
        0 => "No other column is in both files, so nothing else was compared.".to_owned(),
        columns => format!("Columns compared: {columns}."),
    };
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
        && plan.key_is_chosen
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

fn names_of(tables: [&Table; 2], pair: ColumnPair) -> [&str; 2] {
    let [first, second] = tables.map(Table::names);
    [&first[pair.first], &second[pair.second]]
}

fn line(text: &mut String, line: &str) {
    text.push_str(line);
    text.push('\n');
}

fn notes(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) -> Vec<String> {
    let mut all = Vec::new();
    if one_file {
        all.push("Both names lead to the same file.".to_owned());
    } else if comparison.identical {
        all.push("The files are identical, byte for byte.".to_owned());
    }
    if let Some(better) = outcome.better_key {
        let tables = [&comparison.first.table, &comparison.second.table];
        let [name, _] = names_of(tables, better.pair);
        all.push(format!(
            "Almost no row found a partner, so this key may be the wrong one. By '{}' {} find one. \
             To use it, add {}",
            visible(name),
            partnered(better, tables),
            command::key(name)
        ));
    }
    for (i, file) in [&comparison.first, &comparison.second]
        .into_iter()
        .enumerate()
    {
        let answered = super::unclear::answered(comparison, outcome, Side::BOTH[i]);
        all.extend(answered.iter().map(|note| format!("{}: {note}", names[i])));
        let mut add = |note: String| all.push(format!("{}: {note}.", names[i]));
        layout(&file.layout).into_iter().for_each(&mut add);
        file.notes.iter().for_each(|n| add(note(n)));
        let without_key = outcome.matches.without_key[i] as u64;
        if without_key > 0 {
            add(format!(
                "{} no value in the key, so nothing in the other file belongs to {}",
                count(without_key, "row has", "rows have"),
                if without_key == 1 { "it" } else { "them" }
            ));
        }
        let repeated = outcome.matches.repeated_keys[i] as u64;
        if repeated > 0 {
            add(format!(
                "{} in more than one row. Identical rows were paired first, the rest in the order \
                 of the file",
                count(repeated, "key is", "keys are")
            ));
        }
    }
    all
}

/// How the file was read, when it is not the plain way: UTF-8 with commas.
fn layout(layout: &Layout) -> Option<String> {
    let encoding = (!layout.encoding.is_utf_8()).then(|| layout.encoding.name());
    let separator = match layout.separator {
        Some(b',') => None,
        Some(other) => Some(format!("values separated by {}", sign(other))),
        None => Some("one value in each row, because no separator was found".to_owned()),
    };
    let guess = if layout.guessed {
        ". The file does not say its encoding, so this is a guess. If letters look wrong, use \
         --encoding"
    } else {
        ""
    };
    let how = match (encoding, separator) {
        (None, None) => return None,
        (Some(encoding), None) => format!("read as {encoding}"),
        (None, Some(separator)) => format!("read as {separator}"),
        (Some(encoding), Some(separator)) => format!("read as {encoding}, {separator}"),
    };
    Some(how + guess)
}

/// `line 4`, or `lines 4, 7 and more`.
fn places(lines: &Lines) -> String {
    let mut shown: Vec<String> = lines.first.iter().map(ToString::to_string).collect();
    if lines.more {
        shown.push("more".to_owned());
    }
    match shown.split_last() {
        Some((last, [])) => format!("line {last}"),
        Some((last, others)) => format!("lines {} and {last}", others.join(", ")),
        None => String::new(),
    }
}

fn note(note: &Note) -> String {
    match note {
        Note::EmptyRows(lines) => format!(
            "{} skipped, in {}",
            count(lines.count, "empty row was", "empty rows were"),
            places(lines)
        ),
        Note::UnevenRows {
            shorter,
            longer,
            lines,
        } => {
            let shorter = (*shorter > 0)
                .then(|| count(*shorter, "row has fewer values", "rows have fewer values"));
            let longer = (*longer > 0)
                .then(|| count(*longer, "row has more values", "rows have more values"));
            let both: Vec<String> = [shorter, longer].into_iter().flatten().collect();
            format!(
                "{} than the header, in {}",
                both.join(" and "),
                places(lines)
            )
        }
        Note::UnreadableCharacters(lines) => format!(
            "{} not be read and became '\u{FFFD}', in {}. The file is damaged there, or its \
             encoding is another one",
            count(lines.count, "character could", "characters could"),
            places(lines)
        ),
        Note::TextAfterQuote(lines) => format!(
            "{} on after the closing quotation mark, in {}. A mark that belongs to a value has to \
             be written twice, or it gets lost",
            count(lines.count, "value goes", "values go"),
            places(lines)
        ),
        Note::EmptyColumns { count } => format!(
            "{} skipped",
            self::count(
                *count as u64,
                "column without a name and values was",
                "columns without a name and values were"
            )
        ),
        Note::NamelessColumns { count, first } => format!(
            "{} no name. Such a column is called by its letter, like '{first}'",
            self::count(*count as u64, "column has", "columns have")
        ),
        Note::RepeatedNames { count, first } => format!(
            "{} used by more than one column: '{}'. The next one got a number",
            self::count(*count as u64, "name is", "names are"),
            visible(first)
        ),
    }
}
