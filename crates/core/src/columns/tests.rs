use super::*;
use crate::table::tests::table;
use alloc::vec;

/// The columns, for settings with names as `first=second`.
fn columns(
    first: &str,
    second: &str,
    key: &[&str],
    same: &[&str],
) -> Result<Columns, Vec<PlanProblem>> {
    without(first, second, &[], key, same)
}

/// The columns that stay when these are left out.
fn without(
    first: &str,
    second: &str,
    ignored: &[&str],
    key: &[&str],
    same: &[&str],
) -> Result<Columns, Vec<PlanProblem>> {
    let one = |names: &&str| {
        let (first, second) = names.split_once('=').expect("two names");
        [first.to_string(), second.to_string()]
    };
    let spec = CompareSpec {
        rows: RowsBy::Key(key.iter().map(ToString::to_string).collect()),
        same_columns: same.iter().map(one).collect(),
        ignored_columns: ignored.iter().map(ToString::to_string).collect(),
        ..CompareSpec::default()
    };
    Columns::new([&table(first), &table(second)], &spec)
}

fn pair(first: usize, second: usize) -> ColumnPair {
    ColumnPair { first, second }
}

#[test]
fn columns_meet_by_name_in_any_order() {
    let unclear = columns("Id|Name|id |Old|", " PRICE|ID|id|Name|New", &["Id"], &[]);
    let (side, name) = (Side::Second, "Id".into());
    let problem = PlanProblem::UnclearColumn { side, name };
    assert_eq!(unclear.err(), Some(vec![problem]));
    let columns = columns("Id|Name|Price|Old", " PRICE|Id|New|name", &["id"], &[]);
    let columns = columns.expect("fits");
    assert_eq!(columns.key, [pair(0, 1)]);
    let key = columns.key.clone();
    let plan = columns.into_plan(key, MatchedBy::GivenKey);
    assert_eq!(plan.compared, [pair(1, 3), pair(2, 0)]);
    assert_eq!(plan.alone, [vec![3], vec![2]]);
}

#[test]
fn names_that_differ_only_in_case_do_not_get_crossed() {
    let columns = columns("k|a|A", "k|A|a", &["k"], &[]).expect("fits");
    assert_eq!(columns.pairs, [pair(0, 0), pair(1, 2), pair(2, 1)]);
}

#[test]
fn every_problem_is_named_at_once() {
    let key = ["A", "X", "Id", "id"];
    let problems = columns("Id|A", "Id|B", &key, &["A=Id", "A=Y"]).expect_err("does not fit");
    let unknown = |side, name: &str| PlanProblem::UnknownColumn {
        side,
        name: name.into(),
    };
    assert_eq!(
        problems,
        [
            PlanProblem::RepeatedColumn {
                side: Side::First,
                name: "A".into()
            },
            unknown(Side::Second, "Y"),
            unknown(Side::First, "X"),
            unknown(Side::Second, "X"),
            // In the first file `Id` is a column, and in the second one it is a part of `A`.
            PlanProblem::UnclearKey { name: "Id".into() },
            PlanProblem::UnclearKey { name: "id".into() },
        ]
    );
    let twice = columns("Id|A", "Id|A", &["Id", "id"], &[]).expect_err("does not fit");
    assert_eq!(twice, [PlanProblem::RepeatedKey { name: "id".into() }]);
}

#[test]
fn a_column_with_two_names_is_the_key_by_either_of_them() {
    for key in ["Id", "code", "Code"] {
        let columns = columns("Id|Name", "Name|Code", &[key], &["Id=Code"]).expect("fits");
        assert_eq!(columns.key, [pair(0, 1)], "{key}");
        assert_eq!(columns.pairs, [pair(0, 1), pair(1, 0)]);
    }
    // Names given by the person go before equal names.
    let columns = columns("a|b", "a|b", &[], &["a=b"]).expect("fits");
    assert_eq!(
        (columns.pairs, columns.alone),
        (vec![pair(0, 1)], [vec![1], vec![0]])
    );
}

#[test]
fn a_column_left_out_is_neither_compared_nor_alone() {
    let ignored = ["note", "Note", "Old"];
    let left = without("Id|Note|Price|Old", "Id|Price|NOTE|New", &ignored, &[], &[]);
    let left = left.expect("fits");
    assert_eq!(left.pairs, [pair(0, 0), pair(2, 1)]);
    assert_eq!(left.alone, [vec![], vec![3]]);
    let plan = left.into_plan(vec![pair(0, 0)], MatchedBy::ChosenKey);
    assert_eq!(plan.ignored, [vec![1, 3], vec![2]]);
}

#[test]
fn what_cannot_be_left_out_is_named() {
    let problems = |ignored: &[&str], key: &[&str], same: &[&str]| {
        without("Id|a|A|Cost", "Id|a|Price", ignored, key, same).expect_err("does not fit")
    };
    let unknown = |side| {
        let name = "B".into();
        PlanProblem::UnknownColumn { side, name }
    };
    let expected = [unknown(Side::First), unknown(Side::Second)];
    assert_eq!(problems(&["B"], &[], &[]), expected);
    let (side, name) = (Side::First, "a ".into());
    let unclear = PlanProblem::UnclearColumn { side, name };
    assert_eq!(problems(&["a "], &[], &[]), [unclear]);
    let both = |name: &str| [PlanProblem::IgnoredColumn { name: name.into() }];
    assert_eq!(problems(&["id"], &["Id"], &[]), both("Id"));
    let same = ["Cost=Price"];
    assert_eq!(problems(&["Price"], &["Cost"], &same), both("Price"));
    assert_eq!(problems(&["Id", "a"], &[], &[]), [PlanProblem::NothingLeft]);
}
