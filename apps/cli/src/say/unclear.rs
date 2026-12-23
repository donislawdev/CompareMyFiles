//! Numbers and dates that can be read in two ways: the questions, and what was assumed.

use compare_engine::{
    Comparison, DateOrder, DecimalSign, Outcome, Side, Table, Unclear, ValueKind,
};

use super::{FILES, list, visible};
use crate::args::{DATES, DECIMAL};

/// One question about all columns of a kind, because one answer is for all of them.
pub fn unclear(names: &[String; 2], comparison: &Comparison, all: &[Unclear]) -> Vec<String> {
    [ValueKind::Number, ValueKind::Date]
        .into_iter()
        .filter_map(|kind| {
            let of_kind: Vec<Unclear> = all.iter().filter(|u| u.kind == kind).copied().collect();
            let example = of_kind.first()?;
            Some(question(names, comparison, &of_kind, *example))
        })
        .collect()
}

fn question(
    names: &[String; 2],
    comparison: &Comparison,
    all: &[Unclear],
    example: Unclear,
) -> String {
    let table = &comparison.first.table;
    let columns = all.iter().map(|u| table.names()[u.pair.first].as_str());
    let place = |side: Side| {
        let (table, row) = place(comparison, example, side);
        let text = visible(table.cell(example.pair.of(side), row));
        let line = table.line(row);
        format!("'{text}' in line {line} of '{}'", names[side.index()])
    };
    let (what, option, answers) = answers(example.kind);
    let mut text = format!(
        "error: the {what} in {} can be read in two ways, and the result depends on it. For \
         example, {} belongs to {}.",
        list(columns),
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

fn place(comparison: &Comparison, example: Unclear, side: Side) -> (&Table, usize) {
    let file = [&comparison.first, &comparison.second][side.index()];
    (&file.table, example.rows[side.index()] as usize)
}

/// Columns of this file that were read like the other ones, and how to change it.
pub fn answered(comparison: &Comparison, outcome: &Outcome, side: Side) -> Vec<String> {
    let i = side.index();
    let notation = outcome.plan.notation;
    let say = |unclear: &Unclear| {
        let (table, row) = place(comparison, *unclear, side);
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
        format!(
            "'{}' in '{}' can be read in two ways. It was read \
             like the other {what} of this file, which have {how}. If that is wrong, add {option} {}={other}",
            visible(table.cell(column, row)),
            visible(&table.names()[column]),
            FILES[i],
        )
    };
    let of_file = outcome.answered.iter().filter(|unclear| unclear.open[i]);
    of_file.map(say).collect()
}
