//! Numbers and dates that can be read in two ways: the questions, and what was assumed.

use compare_engine::{DateOrder, DecimalSign, Outcome, Side, Table, Unclear, ValueKind};

use super::{FILES, line_word, list, visible};
use crate::args::{DATES, DECIMAL};

/// One question about all columns of a kind, because one answer is for all of them.
pub fn unclear(names: &[String; 2], tables: &[Table; 2], all: &[Unclear]) -> Vec<String> {
    [ValueKind::Number, ValueKind::Date]
        .into_iter()
        .filter_map(|kind| {
            let of_kind: Vec<Unclear> = all.iter().filter(|u| u.kind == kind).copied().collect();
            let example = of_kind.first()?;
            Some(question(names, tables, &of_kind, *example))
        })
        .collect()
}

fn question(names: &[String; 2], tables: &[Table; 2], all: &[Unclear], example: Unclear) -> String {
    let columns = if tables[0].is_list() {
        "these lists".to_owned()
    } else {
        let names = tables[0].names();
        list(all.iter().map(|u| names[u.pair.first].as_str()))
    };
    let place = |side: Side| {
        let (table, row) = place(tables, example, side);
        let text = visible(table.text(example.pair.of(side), row));
        let line = table.line(row);
        let word = line_word(table);
        format!("'{text}' in {word} {line} of '{}'", names[side.index()])
    };
    let (what, option, answers) = answers(example.kind);
    let mut text = format!(
        "error: the {what} in {} can be read in two ways, and the result depends on it. For \
         example, {} belongs to {}.",
        columns,
        place(Side::First),
        place(Side::Second),
    );
    for side in Side::BOTH {
        let i = side.index();
        if all.iter().any(|unclear| unclear.open[i]) {
            let file = FILES[i];
            for (how, answer) in answers {
                text += &format!(
                    "\nIf '{}' writes {how}, add {option} {file}={answer}",
                    names[i]
                );
            }
        }
    }
    text
}

/// What the program calls these values, the option that decides about them, and what each of its
/// values means.
type Answers = (
    &'static str,
    &'static str,
    [(&'static str, &'static str); 2],
);

const fn answers(kind: ValueKind) -> Answers {
    match kind {
        ValueKind::Number => (
            "numbers",
            DECIMAL,
            [
                ("the fraction after a point, as in 1,234.50", "point"),
                ("the fraction after a comma, as in 1.234,50", "comma"),
            ],
        ),
        ValueKind::Date => (
            "dates",
            DATES,
            [
                ("the day first", "day-first"),
                ("the month first", "month-first"),
            ],
        ),
    }
}

fn place(tables: &[Table; 2], example: Unclear, side: Side) -> (&Table, usize) {
    let i = side.index();
    (&tables[i], example.rows[i] as usize)
}

/// Columns of this file that were read like the other ones, and how to change it.
pub fn answered(outcome: &Outcome, side: Side) -> Vec<String> {
    let i = side.index();
    let notation = outcome.plan.notation;
    let say = |unclear: &Unclear| {
        let (table, row) = place(&outcome.tables, *unclear, side);
        let column = unclear.pair.of(side);
        let is_first = match unclear.kind {
            ValueKind::Number => notation.decimal[i] == Some(DecimalSign::Point),
            ValueKind::Date => notation.dates[i] == Some(DateOrder::DayFirst),
        };
        let (what, option, [first, second]) = answers(unclear.kind);
        let ((how, _), (_, other)) = if is_first {
            (first, second)
        } else {
            (second, first)
        };
        let place = if table.is_list() {
            String::new()
        } else {
            format!(" in '{}'", visible(&table.names()[column]))
        };
        format!(
            "'{}'{place} can be read in two ways. It was read like the other {what} of this file, \
             which have {how}. If that is wrong, add {option} {}={other}",
            visible(table.text(column, row)),
            FILES[i],
        )
    };
    let of_file = outcome.answered.iter().filter(|unclear| unclear.open[i]);
    of_file.map(say).collect()
}
