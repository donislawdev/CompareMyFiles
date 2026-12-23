use alloc::format;
use alloc::string::String;

use super::*;
use crate::table::tests::table;

/// Searches among all columns of two tables with the same columns.
fn search(first: &str, second: &str, step: usize) -> Result<KeyGuess, Option<KeyGuess>> {
    let (first, second) = (table(first), table(second));
    let tables = [&first, &second];
    let pair = |column| ColumnPair {
        first: column,
        second: column,
    };
    let pairs: Vec<ColumnPair> = (0..first.names().len()).map(pair).collect();
    let mut search = KeySearch::new(tables, pairs.clone(), &pairs);
    while search.step(tables, step) == Step::More {}
    search.finish()
}

/// The name of the column that was chosen.
fn chosen(first: &str, second: &str) -> Option<String> {
    let guess = search(first, second, 7);
    assert_eq!(
        guess,
        search(first, second, usize::MAX),
        "steps of another size"
    );
    guess
        .ok()
        .map(|g| table(first).names()[g.pair.first].clone())
}

/// A header and one line for each number.
fn text(
    header: &str,
    rows: impl IntoIterator<Item = usize>,
    line: impl Fn(usize) -> String,
) -> String {
    rows.into_iter()
        .fold(header.into(), |text, row| text + "\n" + &line(row))
}

#[test]
fn a_row_number_loses_to_the_column_that_names_the_row() {
    let header = "No|Code|Name|City";
    let line = |number: usize, row: usize| format!("{number}|C{row}|name {row}|city {}", row % 7);
    let first = text(header, 1..60, |row| line(row, row));
    // A new row in the middle moves every number after it.
    let inserted = |number: usize| match number {
        20 => 99,
        later if later > 20 => later - 1,
        same => same,
    };
    let second = text(header, 1..61, |number| line(number, inserted(number)));
    assert_eq!(chosen(&first, &second).as_deref(), Some("Code"));
    // Without the new row both lead to the same pairs, and the first one is as good.
    assert_eq!(chosen(&first, &first).as_deref(), Some("No"));
}

#[test]
fn a_row_number_is_no_proof_even_with_a_single_other_column() {
    // Two rows are gone and two are new, so by their numbers all rows of both files meet.
    let line = |number: usize, row: usize| format!("{number}|C{row}");
    let first = text("No|Code", 1..11, |row| line(row, row));
    let second = text("No|Code", 1..11, |number| line(number, number + 2));
    assert_eq!(chosen(&first, &second).as_deref(), Some("Code"));
    // It is still better than nothing.
    let first = text("No|State", 1..11, |row| format!("{row}|x"));
    assert_eq!(chosen(&first, &first).as_deref(), Some("No"));
}

#[test]
fn a_real_number_that_happens_to_count_wins_against_a_changing_column() {
    let line = |row: usize, mail: usize| format!("m{mail}@example.org|{row}");
    let first = text("Mail|Id", 1..41, |row| line(row, row));
    let second = text("Mail|Id", 1..41, |row| {
        line(row, if row == 7 { 99 } else { row })
    });
    assert_eq!(chosen(&first, &second).as_deref(), Some("Id"));
}

#[test]
fn a_unique_column_whose_values_change_is_not_the_key() {
    let line = |row: usize, price: usize| format!("{price}.99|{row}|same");
    let first = text("Price|Id|State", 0..50, |row| line(row, row + 100));
    let second = text("Price|Id|State", 0..50, |row| {
        line(row, row + 100 + usize::from(row == 9) * 500)
    });
    assert_eq!(chosen(&first, &second).as_deref(), Some("Id"));
}

#[test]
fn a_few_repeated_values_do_not_spoil_a_key() {
    let first = text("Id|Name", 0..40, |row| format!("{}|name {row}", row.max(2)));
    let second = text("Id|Name", 0..40, |row| {
        format!("{}|other {row}", row.max(2))
    });
    assert_eq!(chosen(&first, &second).as_deref(), Some("Id"));
}

#[test]
fn a_rare_change_in_a_long_table_is_not_missed() {
    // The rows looked at are far apart, so one changed address is not among them, and by them
    // both columns are equally good.
    let rows = LOOKED_AT * 3;
    let looked_at: Vec<usize> = spread(rows, LOOKED_AT).collect();
    let missed = (0..rows)
        .find(|row| looked_at.binary_search(row).is_err())
        .expect("a row");
    let table = |changed: Option<usize>| {
        text("Mail|Id", 0..rows, |row| {
            let mark = if changed == Some(row) { "new" } else { "" };
            format!("{mark}m{row}@example.org|{row}")
        })
    };
    let guess = search(&table(None), &table(Some(missed)), 10_000).expect("a key");
    assert_eq!((guess.pair.first, guess.looked_at), (1, LOOKED_AT));
}

#[test]
fn when_nothing_leads_from_row_to_row_there_is_no_key() {
    let repeated = |row: usize| format!("{}|{}", row % 5, row % 3);
    let table = text("A|B", 0..30, repeated);
    assert_eq!(search(&table, &table, 9), Err(None));
    assert_eq!(search("A|B\n|x\n|x", "A|B\n|x\n|x", 9), Err(None));
    // Unique, but only a few of the rows are in both files. That has to be said by a person.
    let first = text("Id|S", 0..100, |row| format!("{row}|s"));
    let second = text("Id|S", 90..300, |row| format!("{row}|s"));
    let Err(Some(weak)) = search(&first, &second, 9) else {
        panic!("{:?}", search(&first, &second, 9));
    };
    assert_eq!(
        (weak.pair.first, weak.partnered, weak.looked_at),
        (0, 10, 100)
    );
}

#[test]
fn a_part_of_a_longer_file_is_found_from_both_sides() {
    let long = text("Kind|Id", 0..25_000, |row| format!("k|{row}"));
    let short = text("Kind|Id", 7_000..7_010, |row| format!("k|{row}"));
    for (first, second) in [(&long, &short), (&short, &long)] {
        let guess = search(first, second, 10_000).expect("a key");
        assert_eq!(
            (guess.pair.first, guess.partnered, guess.looked_at),
            (1, 10, 10)
        );
    }
}

#[test]
fn without_rows_the_first_column_will_do() {
    assert_eq!(chosen("Id|V", "Id|V\n1|x").as_deref(), Some("Id"));
}
