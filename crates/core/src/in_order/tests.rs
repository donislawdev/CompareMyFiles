use super::*;
use crate::matches::InOrder;
use crate::table::tests::table;
use crate::{Allowed, CompareSpec, Distance, MatchedBy, Plan, Planner, RowsBy, Table};
use alloc::string::{String, ToString};
use proptest::prelude::*;

/// The settings for rows in their order.
fn in_order() -> CompareSpec {
    CompareSpec {
        rows: RowsBy::Order,
        ..CompareSpec::default()
    }
}

fn plan(tables: [&Table; 2], spec: &CompareSpec) -> Plan {
    let planner = Planner::new(tables, spec, false).expect("fits");
    let plan = planner.finish().expect("nothing to ask");
    assert_eq!(plan.by, MatchedBy::Order);
    plan
}

fn matches(first: &Table, second: &Table, spec: &CompareSpec, cells: usize) -> Matches {
    matches_split([first, second], spec, cells, None)
}

/// With gaps split until they have not more pairs of rows than this. Large files are always
/// split, and with it small ones go the same way.
fn matches_split(
    [first, second]: [&Table; 2],
    spec: &CompareSpec,
    cells: usize,
    small: Option<usize>,
) -> Matches {
    let plan = plan([first, second], spec);
    let sides = Sides {
        first,
        second,
        plan: &plan,
    };
    let mut matcher = OrderMatcher::new(sides);
    matcher.small = small.unwrap_or(matcher.small);
    while matcher.step(sides, cells) == Step::More {}
    matcher.finish()
}

fn partners(found: &Matches) -> Vec<Option<usize>> {
    let rows = found.pairs() + found.alone(Side::First).len();
    (0..rows).map(|row| found.partner(row)).collect()
}

/// Partners by row, for tables written in one line each. Both ways give the same ones.
fn meet(first: &str, second: &str) -> (Vec<Option<usize>>, InOrder) {
    let (first, second) = (table(first), table(second));
    let found = matches(&first, &second, &in_order(), 7);
    let split = matches_split([&first, &second], &in_order(), 7, Some(SMALL));
    assert_eq!(found, split);
    (partners(&found), found.in_order.expect("in order"))
}

#[test]
fn a_row_more_does_not_move_the_others() {
    let first = "Day|Name|Sum\nMon|tea|5\nMon|milk|7\nTue|tea|5\nTue|bread|9";
    let second = "Day|Name|Sum\nMon|tea|5\nMon|NEW|1\nMon|milk|7\nTue|tea|6\nTue|bread|9";
    let (partners, found) = meet(first, second);
    assert_eq!(partners, [Some(0), Some(2), Some(3), Some(4)]);
    assert_eq!(found, InOrder::default());
}

/// The rows got no new numbers when the first one was removed, so the numbers say which it was.
#[test]
fn a_number_that_stayed_with_its_row_counts() {
    let (partners, _) = meet("Name|No\ntea|1\ntea|2\ntea|3", "Name|No\ntea|2\ntea|3");
    assert_eq!(partners, [None, Some(0), Some(1)]);
    let (partners, _) = meet("Name|No\nmilk|1\ntea|2\nbread|3", "Name|No\ntea|1\nbread|2");
    assert_eq!(partners, [None, Some(0), Some(1)]);
}

/// In a statement of an account one more payment changes the balance in every row below it, and
/// the number of the row too. Then no row is the same any more.
#[test]
fn rows_meet_also_when_none_of_them_is_the_same() {
    let rows = |more: Option<usize>| {
        let mut balance = 1000;
        let rows = (0..60).flat_map(|row| {
            let added = (more == Some(row)).then_some(("coffee", 3));
            let word = ["card", "transfer", "fee"][row % 3];
            added.into_iter().chain([(word, 10 + row % 7)])
        });
        let line = |(number, (word, sum)): (usize, (&str, usize))| {
            balance -= sum;
            format_row(&[
                &(number + 1).to_string(),
                word,
                &sum.to_string(),
                &balance.to_string(),
            ])
        };
        rows.enumerate()
            .map(line)
            .fold(String::from("No|What|Sum|Balance"), |all, row| all + &row)
    };
    let (partners, found) = meet(&rows(None), &rows(Some(4)));
    let expected = (0..60).map(|row| Some(row + usize::from(row >= 4)));
    assert_eq!(partners, expected.collect::<Vec<_>>());
    assert_eq!(found, InOrder::default());
}

fn format_row(cells: &[&str]) -> String {
    "\n".to_string() + &cells.join("|")
}

#[test]
fn rows_meet_however_their_values_are_written() {
    let rows = |day: &str, half: &str, first: &str| {
        (100..150).fold(String::from("Day|Sum") + first, |all, sum: u32| {
            all + &format_row(&[day, &(sum.to_string() + half)])
        })
    };
    let first = rows("2026-04-03", ".5", "");
    let second = rows("3/4/2026", ",50", "\n01.01.2020|9");
    let (partners, found) = meet(&first, &second);
    assert!((0..50).map(|row| Some(row + 1)).eq(partners));
    assert_eq!(found, InOrder::default());
}

#[test]
fn numbers_that_are_close_make_rows_alike() {
    let rows = |shift: f64, more: &str| {
        (0..40).fold(String::from("x|y"), |all, row| {
            let (x, y) = (f64::from(row) * 1.5 + shift, f64::from(row * row) + shift);
            let more = if row == 9 { more } else { "" };
            all + more + &format_row(&[&x.to_string(), &y.to_string()])
        })
    };
    let (first, second) = (table(&rows(0.0, "")), table(&rows(0.001, "\n-7|-7")));
    let mut spec = in_order();
    let by_place = matches(&first, &first, &spec, 9);
    assert_eq!(by_place.pairs(), 40);
    // Without a tolerance no value is the same, and nothing says which rows belong together.
    assert_eq!(matches(&first, &second, &spec, 9).pairs(), 0);
    spec.allowed = Allowed {
        distance: Distance::read("0.01"),
        ..Allowed::default()
    };
    let found = matches(&first, &second, &spec, 9);
    let expected = (0..40).map(|row| Some(row + usize::from(row >= 9)));
    assert!(expected.eq(partners(&found)));
}

#[test]
fn rows_with_nothing_in_common_meet_only_by_their_place() {
    let (partners, found) = meet("a|b\n1|1\n2|2\n3|3", "a|b\n1|1\n8|9\n3|3");
    assert_eq!(partners, [Some(0), Some(1), Some(2)]);
    assert_eq!(found.by_place, 1);
    // With one row more on one side nobody can say which of them it would be.
    let (partners, found) = meet("a|b\n1|1\n2|2\n3|3", "a|b\n1|1\n8|9\n7|6\n3|3");
    assert_eq!(partners, [Some(0), None, Some(3)]);
    assert_eq!(found, InOrder::default());
    // Half of the values is enough, and then they do say it.
    let (partners, _) = meet("a|b\n1|1\n2|2\n3|3", "a|b\n1|1\n8|9\n7|2\n3|3");
    assert_eq!(partners, [Some(0), Some(2), Some(3)]);
}

#[test]
fn rows_in_another_place_are_counted() {
    let (partners, found) = meet("a|b\n1|1\n2|2\n3|3\n4|4", "a|b\n4|4\n1|1\n2|2\n3|3");
    assert_eq!(partners, [Some(1), Some(2), Some(3), None]);
    assert_eq!(found.moved, 1);
    // The same row twice in one file and once in the other one is only one that moved.
    let (_, found) = meet("a|b\n9|9\n9|9\n1|1\n2|2\n3|3", "a|b\n1|1\n2|2\n3|3\n9|9");
    assert_eq!(found.moved, 1);
}

#[test]
fn where_every_row_repeats_runs_of_them_hold_the_files_together() {
    let row = |row: usize| ["\nok|1", "\nok|2", "\nbad|1"][row * row / 7 % 3];
    let first = (0..3000)
        .map(row)
        .fold(String::from("a|b"), |all, row| all + row);
    let second = (0..3000).fold(String::from("a|b"), |all, at| match at {
        50 => all + "\nnew|7" + row(at),
        1500 => all,
        _ => all + row(at),
    });
    let (partners, found) = meet(&first, &second);
    assert_eq!(partners.iter().flatten().count(), 2999);
    assert_eq!((partners[49], partners[51]), (Some(49), Some(52)));
    assert_eq!((partners[2999], found), (Some(2999), InOrder::default()));
}

/// Two files with nothing in common are the most work there is.
#[test]
fn the_work_has_a_limit_and_it_is_said() {
    const ROWS: usize = 3_000;
    let text = |from: usize, rows: usize| {
        let row = |v: usize| {
            let own = "x".to_string() + &v.to_string();
            format_row(&[&own, "same", &own])
        };
        (from..from + rows).fold(String::from("a|b|c"), |text, v| text + &row(v))
    };
    let tables = (table(&text(0, ROWS)), table(&text(ROWS, ROWS + 1)));
    let plan = plan([&tables.0, &tables.1], &in_order());
    let sides = Sides {
        first: &tables.0,
        second: &tables.1,
        plan: &plan,
    };
    let untried = |limit: usize| {
        let mut matcher = OrderMatcher::new(sides);
        while matcher.step(sides, 100_000) == Step::More {
            if let Stage::Filling([work, _], None) = &mut matcher.stage {
                *work = limit.min(*work);
            }
        }
        matcher.finish().in_order.expect("in order").untried
    };
    assert_eq!(untried(1_000_000), [ROWS as u64, ROWS as u64 + 1]);
    // Every way fits into the real limit.
    assert_eq!(untried(WORK), [0, 0]);
}

#[derive(Debug, Clone, Copy)]
enum Edit {
    Keep,
    Change(usize),
    Remove,
    AddBefore,
}

fn edits() -> impl Strategy<Value = Vec<Edit>> {
    let edit = prop_oneof![
        6 => Just(Edit::Keep),
        2 => (0..4_usize).prop_map(Edit::Change),
        1 => Just(Edit::Remove),
        1 => Just(Edit::AddBefore),
    ];
    proptest::collection::vec(edit, 0..120)
}

proptest! {
    /// Every row has values of its own, so it is known which one became which.
    #[test]
    fn every_row_that_stayed_finds_itself(edits in edits(), cells in 1..500_usize) {
        let mut second = String::from("a|b|c|d");
        let mut first = second.clone();
        let mut expected = Vec::new();
        let mut next = 0;
        for (row, edit) in edits.iter().enumerate() {
            let mut values = ["a", "b", "c", "d"].map(|column| column.to_string() + &row.to_string());
            first += &format_row(&values.each_ref().map(String::as_str));
            match edit {
                Edit::Remove => {
                    expected.push(None);
                    continue;
                }
                Edit::AddBefore => {
                    let new = "new".to_string() + &row.to_string();
                    second += &format_row(&[&*new; 4]);
                    next += 1;
                }
                Edit::Change(column) => values[*column] += "?",
                Edit::Keep => {}
            }
            second += &format_row(&values.each_ref().map(String::as_str));
            expected.push(Some(next));
            next += 1;
        }
        let tables = (table(&first), table(&second));
        let found = matches(&tables.0, &tables.1, &in_order(), cells);
        let split = matches_split([&tables.0, &tables.1], &in_order(), cells, Some(SMALL));
        for found in [&found, &split] {
            for (row, (found, expected)) in partners(found).iter().zip(&expected).enumerate() {
                // A row that was removed can stand where a new one was added.
                prop_assert!(found == expected || expected.is_none(), "row {}", row);
            }
        }
        let other = matches(&tables.0, &tables.1, &in_order(), usize::MAX);
        prop_assert_eq!(found, other);
    }

    /// Rows of a few values repeat all the time, so many answers are right. All of them keep the
    /// order, and none of them leaves two rows apart that are the same and next to each other.
    #[test]
    fn pairs_never_cross(first in rows(), second in rows(), cells in 1..200_usize) {
        let (first, second) = (table(&first), table(&second));
        for small in [None, Some(SMALL)] {
            let found = matches_split([&first, &second], &in_order(), cells, small);
            let pairs: Vec<usize> = partners(&found).into_iter().flatten().collect();
            prop_assert!(pairs.windows(2).all(|pair| pair[0] < pair[1]));
            prop_assert_eq!(found.pairs(), pairs.len());
        }
    }
}

fn rows() -> impl Strategy<Value = String> {
    let row = proptest::collection::vec(prop_oneof!["[ab]?", "[12],5", "[12][.]50"], 3);
    let line = |row: Vec<String>| format_row(&row.iter().map(String::as_str).collect::<Vec<_>>());
    proptest::collection::vec(row.prop_map(line), 0..90)
        .prop_map(|rows| String::from("a|b|c") + &rows.concat())
}
