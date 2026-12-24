//! What was unusual about the files, below the result.

use compare_engine::{Comparison, Layout, Lines, Note, Outcome, Side};

use super::{command, count, names_of, partnered, sign, visible};

pub fn line(text: &mut String, line: &str) {
    text.push_str(line);
    text.push('\n');
}

/// What was unusual, below everything else.
pub fn notes(
    text: &mut String,
    names: &[String; 2],
    comparison: &Comparison,
    outcome: &Outcome,
    one_file: bool,
) {
    let notes = all_notes(names, comparison, outcome, one_file);
    if !notes.is_empty() {
        line(text, "\nNotes");
        notes
            .iter()
            .for_each(|note| line(text, &format!("  {note}")));
    }
}

fn all_notes(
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
        let tables = outcome.tables.each_ref();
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
        let answered = super::unclear::answered(outcome, Side::BOTH[i]);
        all.extend(answered.iter().map(|note| format!("{}: {note}", names[i])));
        let mut add = |note: String| all.push(format!("{}: {note}.", names[i]));
        let is_list = outcome.plan.is_list;
        layout(&file.layout, is_list).into_iter().for_each(&mut add);
        // A list has no header, so no row of it is shorter or longer than one.
        let is_about_it = |note: &&Note| !is_list || !matches!(note, Note::UnevenRows { .. });
        file.notes
            .iter()
            .filter(is_about_it)
            .for_each(|n| add(note(n)));
        let without_key = outcome.matches.without_key[i] as u64;
        if without_key > 0 && is_list {
            add(format!(
                "{} skipped",
                count(
                    without_key,
                    "line with nothing but spaces was",
                    "lines with nothing but spaces were"
                )
            ));
        } else if without_key > 0 {
            add(format!(
                "{} no value in the key, so nothing in the other file belongs to {}",
                count(without_key, "row has", "rows have"),
                if without_key == 1 { "it" } else { "them" }
            ));
        }
        let repeated = outcome.matches.repeated_keys[i] as u64;
        if repeated > 0 && !is_list {
            add(format!(
                "{} in more than one row. Rows with the same values were paired first, the rest in \
                 the order of the file",
                count(repeated, "key is", "keys are")
            ));
        }
    }
    all
}

/// How the file was read, when it is not the plain way: UTF-8 with commas.
fn layout(layout: &Layout, is_list: bool) -> Option<String> {
    let encoding = (!layout.encoding.is_utf_8()).then(|| layout.encoding.name());
    let separator = match layout.separator {
        Some(b',') => None,
        _ if is_list => None,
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
