//! The result of a comparison.

use compare_engine::{Comparison, Note, Outcome};

use super::{count, list, rows, visible};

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

fn note(note: &Note) -> String {
    match note {
        Note::EmptyRows { count } => {
            format!(
                "{} skipped",
                self::count(*count, "empty row was", "empty rows were")
            )
        }
        Note::UnevenRows {
            shorter,
            longer,
            first,
        } => {
            let shorter = (*shorter > 0)
                .then(|| count(*shorter, "row has fewer values", "rows have fewer values"));
            let longer = (*longer > 0)
                .then(|| count(*longer, "row has more values", "rows have more values"));
            let both: Vec<String> = [shorter, longer].into_iter().flatten().collect();
            format!(
                "{} than the header, starting in line {first}",
                both.join(" and ")
            )
        }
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
