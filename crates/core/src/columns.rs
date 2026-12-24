//! Which columns of the two files belong together, by the settings and by their names.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::plan::{MatchedBy, Plan};
use crate::spec::{CompareSpec, RowsBy};
use crate::{Allowed, ColumnPair, Notation, PlanProblem, Side, Table};

/// The columns of two files, put together by the settings and by their names.
#[derive(Debug, PartialEq, Eq)]
pub struct Columns {
    /// What the person gave as the key. The pairs are among `pairs` too.
    pub key: Vec<ColumnPair>,
    /// Columns both files have, in the order of the first one.
    pub pairs: Vec<ColumnPair>,
    /// Columns only one of the files has, for each file.
    pub alone: [Vec<usize>; 2],
    notation: Notation,
    allowed: Allowed,
}

impl Columns {
    /// # Errors
    /// Every reason why these settings do not fit these files, not only the first one.
    pub fn new(tables: [&Table; 2], spec: &CompareSpec) -> Result<Self, Vec<PlanProblem>> {
        let mut problems = Vec::new();
        let given = given_pairs(tables, &spec.same_columns, &mut problems);
        let left = |side: Side| -> Vec<usize> {
            let table = tables[side.index()];
            let is_free = |c: &usize| !table.is_blank(*c) && given.iter().all(|p| p.of(side) != *c);
            (0..table.names().len()).filter(is_free).collect()
        };
        let (mut pairs, alone) = pair_by_name(tables, left(Side::First), left(Side::Second));
        let mut key: Vec<ColumnPair> = Vec::new();
        for name in spec.rows.key() {
            match key_column(tables, &given, name) {
                Ok(pair)
                    if key
                        .iter()
                        .any(|k| k.first == pair.first || k.second == pair.second) =>
                {
                    problems.push(PlanProblem::RepeatedKey { name: name.clone() });
                }
                Ok(pair) => key.push(pair),
                Err(more) => problems.extend(more),
            }
        }
        pairs.extend(given);
        if spec.rows == RowsBy::Order && pairs.is_empty() && problems.is_empty() {
            problems.push(PlanProblem::NothingInCommon);
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        pairs.sort_unstable_by_key(|p| p.first);
        Ok(Self {
            key,
            pairs,
            alone,
            notation: spec.notation,
            allowed: spec.allowed.clone(),
        })
    }

    #[must_use]
    pub fn into_plan(self, key: Vec<ColumnPair>, by: MatchedBy) -> Plan {
        let mut compared = self.pairs;
        compared.retain(|pair| key.iter().all(|k| k != pair));
        Plan {
            key,
            by,
            compared,
            alone: self.alone,
            notation: self.notation,
            allowed: self.allowed,
        }
    }
}

/// The columns the person called one, although their names differ.
fn given_pairs(
    tables: [&Table; 2],
    names: &[[String; 2]],
    problems: &mut Vec<PlanProblem>,
) -> Vec<ColumnPair> {
    let mut given: Vec<ColumnPair> = Vec::new();
    for names in names {
        let found = Side::BOTH.map(|side| {
            let name = &names[side.index()];
            let column = find(tables[side.index()], name, side)
                .map_err(|p| problems.push(p))
                .ok()?;
            if given.iter().any(|pair| pair.of(side) == column) {
                let name = name.clone();
                problems.push(PlanProblem::RepeatedColumn { side, name });
            }
            Some(column)
        });
        if let [Some(first), Some(second)] = found {
            given.push(ColumnPair { first, second });
        }
    }
    given
}

/// The key by its name. One of two names the person gave to a column is enough.
fn key_column(
    tables: [&Table; 2],
    given: &[ColumnPair],
    name: &str,
) -> Result<ColumnPair, Vec<PlanProblem>> {
    let found = Side::BOTH.map(|side| find(tables[side.index()], name, side));
    let has = |pair: &&ColumnPair| {
        Side::BOTH
            .iter()
            .any(|&side| found[side.index()].as_ref().ok() == Some(&pair.of(side)))
    };
    let mut known = given.iter().filter(has);
    match (known.next(), known.next(), found) {
        // The name leads to this pair, and in the other file to nothing else.
        (Some(pair), None, [first, second])
            if first.as_ref().map_or(true, |c| *c == pair.first)
                && second.as_ref().map_or(true, |c| *c == pair.second) =>
        {
            Ok(*pair)
        }
        (Some(_), _, _) => Err(vec![PlanProblem::UnclearKey {
            name: name.to_string(),
        }]),
        (None, _, [Ok(first), Ok(second)]) => Ok(ColumnPair { first, second }),
        (None, _, found) => Err(found.into_iter().filter_map(Result::err).collect()),
    }
}

/// Letter case and outer spaces do not make another name. The rules are the ones of Unicode
/// and not of the language of the system, so every computer gives the same answer.
fn loose(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Whether two names of columns are one name, apart from letter case and outer spaces.
#[must_use]
pub fn is_same_name(one: &str, other: &str) -> bool {
    loose(one) == loose(other)
}

fn find(table: &Table, name: &str, side: Side) -> Result<usize, PlanProblem> {
    let names = table.names();
    if let Some(exact) = names.iter().position(|n| n == name) {
        return Ok(exact);
    }
    let wanted = loose(name);
    let mut like = (0..names.len()).filter(|&c| loose(&names[c]) == wanted);
    match (like.next(), like.next()) {
        (Some(only), None) => Ok(only),
        (None, _) => Err(PlanProblem::UnknownColumn {
            side,
            name: name.to_string(),
        }),
        (Some(_), Some(_)) => Err(PlanProblem::UnclearColumn {
            side,
            name: name.to_string(),
        }),
    }
}

/// Pairs columns by name. The exact name goes first, so that `id` and `ID` in both files do
/// not get crossed.
fn pair_by_name(
    [first, second]: [&Table; 2],
    mut first_left: Vec<usize>,
    mut second_left: Vec<usize>,
) -> (Vec<ColumnPair>, [Vec<usize>; 2]) {
    let mut pairs = Vec::new();
    let exact: fn(&str) -> String = ToString::to_string;
    for form in [exact, loose] {
        let mut waiting: BTreeMap<String, VecDeque<usize>> = BTreeMap::new();
        for &c in &second_left {
            waiting
                .entry(form(&second.names()[c]))
                .or_default()
                .push_back(c);
        }
        first_left.retain(|&c| {
            let partner = waiting
                .get_mut(&form(&first.names()[c]))
                .and_then(VecDeque::pop_front);
            if let Some(second) = partner {
                pairs.push(ColumnPair { first: c, second });
            }
            partner.is_none()
        });
        second_left = waiting.into_values().flatten().collect();
        second_left.sort_unstable();
    }
    (pairs, [first_left, second_left])
}

#[cfg(test)]
mod tests {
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
        let one = |names: &&str| {
            let (first, second) = names.split_once('=').expect("two names");
            [first.to_string(), second.to_string()]
        };
        let spec = CompareSpec {
            rows: RowsBy::Key(key.iter().map(ToString::to_string).collect()),
            same_columns: same.iter().map(one).collect(),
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
}
