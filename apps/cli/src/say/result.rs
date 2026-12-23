//! The result of a comparison.

use compare_engine::{Comparison, Layout, Lines, Note, Outcome};

use super::{count, list, rows, sign, visible};

const FILES: [&str; 2] = ["first", "second"];

pub fn result(
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) -> String {
    let Outcome { plan, ledger, .. } = outcome;
    let tables = [&comparison.first.table, &comparison.second.table];
    let [first, second] = ledger.files;
    let key = list(
        plan.key
            .iter()
            .map(|pair| tables[0].names()[pair.first].as_str()),
    );
    let compared = plan.compared.len();
    let mut text = format!(
        "{} ({})  {} ({})\nRows matched by: {key}. Columns compared: {compared}.\n\n\
         {} changed   {} the same\n\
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
    if !outcome.differs() {
        line(&mut text, "\nNo differences.");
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
    for (i, file) in [&comparison.first, &comparison.second]
        .into_iter()
        .enumerate()
    {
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
