//! What was unusual about the files, below the result.

use compare_engine::{
    Comparison, File, Form, Header, InOrder, Layout, Lines, Note, Outcome, Side, TextForm,
};

use super::{command, count, header, line_word, names_of, partnered, rows, sheet, sign, visible};
use crate::args::KEY;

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
    all.extend(header::doubts(names, comparison));
    all.extend(outcome.matches.in_order.iter().flat_map(in_order));
    let files = [&comparison.first, &comparison.second];
    let [first, second] = [0, 1].map(|i| of_file(i, files[i], outcome));
    let (both, first): (Vec<_>, Vec<_>) = first.into_iter().partition(|note| second.contains(note));
    let second = second.into_iter().filter(|note| !both.contains(note));
    let second: Vec<String> = second.collect();
    for (name, notes) in [
        ("Both files", &both),
        (&names[0], &first),
        (&names[1], &second),
    ] {
        all.extend(notes.iter().map(|note| format!("{name}: {note}")));
    }
    all
}

fn of_file(i: usize, file: &File, outcome: &Outcome) -> Vec<String> {
    let mut all = super::unclear::answered(outcome, Side::BOTH[i]);
    let mut add = |note: String| all.push(note + ".");
    let is_list = outcome.plan.is_list();
    let place = header::place(file).filter(|_| !is_list);
    let layout = layout(&file.layout, is_list);
    place.into_iter().chain(layout).for_each(&mut add);
    // A list has no header, so no row of it is shorter or longer than one.
    let is_about_it = |note: &&Note| !is_list || !matches!(note, Note::UnevenRows { .. });
    file.notes
        .iter()
        .filter(is_about_it)
        .filter_map(|note| said(note, file))
        .for_each(&mut add);
    let without_key = outcome.matches.without_key[i] as u64;
    if without_key > 0 && is_list {
        let word = line_word(&file.table);
        let what = count(without_key, word, &format!("{word}s"));
        let were = if without_key == 1 { "was" } else { "were" };
        add(format!("{what} with nothing but spaces {were} skipped"));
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
    all
}

/// What the person should know before trusting rows that were matched by their order.
fn in_order(found: &InOrder) -> impl Iterator<Item = String> {
    let by_place = if found.by_place == 1 {
        "1 changed row has less than half of its values the same. It was matched only because it \
         stands in the same place in both files."
            .to_owned()
    } else {
        format!(
            "{} changed rows have less than half of their values the same. They were matched only \
             because they stand in the same place in both files.",
            found.by_place
        )
    };
    let [first, second] = found.untried.map(rows);
    let untried = format!(
        "{first} of the first file and {second} of the second one differ so much that not every \
         way to match them was tried, so there may be a better one. If a column, or a few of them \
         together, tells the rows apart, use {KEY}."
    );
    let is_untried = found.untried != [0; 2];
    let all = [(found.by_place > 0, by_place), (is_untried, untried)];
    all.into_iter()
        .filter_map(|(is_there, note)| is_there.then_some(note))
}

/// How the file was read, when it is not the plain way of a text: UTF-8 with commas.
fn layout(layout: &Layout, is_list: bool) -> Option<String> {
    match &layout.form {
        Form::Text(form) => text(*form, is_list),
        Form::Sheet { name } => Some(format!("read from the sheet '{}'", visible(name))),
    }
}

fn text(form: TextForm, is_list: bool) -> Option<String> {
    let encoding = (!form.encoding.is_utf_8()).then(|| form.encoding.name());
    let separator = match form.separator {
        Some(b',') => None,
        _ if is_list => None,
        Some(other) => Some(format!("values separated by {}", sign(other))),
        None => Some("one value in each row, because no separator was found".to_owned()),
    };
    let guess = if form.guessed {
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

/// Nothing for what is said above all notes about the files.
fn said(note: &Note, file: &File) -> Option<String> {
    let word = line_word(&file.table);
    // `line 4`, or `lines 4, 7 and more`.
    let places = |lines: &Lines| {
        let is_one = lines.first.len() == 1 && !lines.more;
        let many = if is_one { "" } else { "s" };
        format!("{word}{many} {}", sheet::joined(lines))
    };
    let text = match note {
        Note::TitleAbove { .. } | Note::DataInHeader { .. } => return None,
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
            let first = match file.layout.header {
                Header::Absent => "first row",
                Header::First | Header::In(_) => "header",
            };
            format!(
                "{} than the {first}, in {}",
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
        of_a_sheet => return sheet::said(of_a_sheet),
    };
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_that_are_not_sure_are_said_in_their_number() {
        let said = |by_place, untried| {
            let found = InOrder {
                by_place,
                untried,
                moved: 0,
            };
            in_order(&found).collect::<Vec<_>>()
        };
        assert_eq!(said(0, [0; 2]), Vec::<String>::new());
        let [one] = &said(1, [0; 2])[..] else {
            panic!("one note")
        };
        assert!(one.starts_with("1 changed row has less than half of its values"));
        let [many, untried] = &said(2, [1, 30])[..] else {
            panic!("two notes")
        };
        assert!(many.starts_with("2 changed rows have less than half of their values"));
        let start = "1 row of the first file and 30 rows of the second one differ so much";
        assert!(untried.starts_with(start), "{untried}");
    }
}
