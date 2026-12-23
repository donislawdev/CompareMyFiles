//! What will be compared with what, decided before anything is compared.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{PlanProblem, Side, Table};

/// The settings of a comparison. The window, the page and the console fill in this one type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompareSpec {
    /// Names of the columns that together say which rows belong together.
    pub key: Vec<String>,
}

/// The same column in both files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnPair {
    pub first: usize,
    pub second: usize,
}

impl ColumnPair {
    #[must_use]
    pub const fn of(self, side: Side) -> usize {
        match side {
            Side::First => self.first,
            Side::Second => self.second,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub key: Vec<ColumnPair>,
    /// Columns whose values are compared, without the key.
    pub compared: Vec<ColumnPair>,
    /// Columns only one of the files has, for each file.
    pub alone: [Vec<usize>; 2],
}

/// Two tables and the plan of comparing them, which every step needs together.
#[derive(Clone, Copy)]
pub struct Sides<'a> {
    pub first: &'a Table,
    pub second: &'a Table,
    pub plan: &'a Plan,
}

impl<'a> Sides<'a> {
    #[must_use]
    pub const fn table(self, side: Side) -> &'a Table {
        match side {
            Side::First => self.first,
            Side::Second => self.second,
        }
    }

    /// The cells of one row in these columns.
    pub(crate) fn cells(
        self,
        columns: &'a [ColumnPair],
        side: Side,
        row: usize,
    ) -> impl Iterator<Item = &'a str> {
        let table = self.table(side);
        columns
            .iter()
            .map(move |pair| table.cell(pair.of(side), row))
    }
}

/// # Errors
/// Every reason why these settings do not fit these files, not only the first one.
pub fn make_plan(
    first: &Table,
    second: &Table,
    spec: &CompareSpec,
) -> Result<Plan, Vec<PlanProblem>> {
    let mut problems = Vec::new();
    let mut key: Vec<ColumnPair> = Vec::new();
    if spec.key.is_empty() {
        problems.push(PlanProblem::NoKey);
    }
    for name in &spec.key {
        let found = [(first, Side::First), (second, Side::Second)].map(|(table, side)| {
            find(table, name, side)
                .map_err(|problem| problems.push(problem))
                .ok()
        });
        let [Some(first), Some(second)] = found else {
            continue;
        };
        if key.iter().any(|k| k.first == first || k.second == second) {
            problems.push(PlanProblem::RepeatedKey { name: name.clone() });
        }
        key.push(ColumnPair { first, second });
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let left = |table: &Table, used: &dyn Fn(usize) -> bool| -> Vec<usize> {
        (0..table.names().len())
            .filter(|&c| !table.is_blank(c) && !used(c))
            .collect()
    };
    let first_left = left(first, &|c| key.iter().any(|k| k.first == c));
    let second_left = left(second, &|c| key.iter().any(|k| k.second == c));
    let (compared, alone) = pair_columns(first, second, first_left, second_left);
    Ok(Plan {
        key,
        compared,
        alone,
    })
}

/// Letter case and outer spaces do not make another name. The rules are the ones of Unicode
/// and not of the language of the system, so every computer gives the same answer.
fn loose(name: &str) -> String {
    name.trim().to_lowercase()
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
fn pair_columns(
    first: &Table,
    second: &Table,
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
    pairs.sort_unstable_by_key(|p| p.first);
    (pairs, [first_left, second_left])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::tests::table;
    use alloc::vec;

    fn plan(first: &str, second: &str, key: &[&str]) -> Result<Plan, Vec<PlanProblem>> {
        let key = key.iter().map(ToString::to_string).collect();
        make_plan(&table(first), &table(second), &CompareSpec { key })
    }

    fn pair(first: usize, second: usize) -> ColumnPair {
        ColumnPair { first, second }
    }

    #[test]
    fn columns_meet_by_name_in_any_order() {
        let plan = plan("Id|Name|id |Old|", " PRICE|ID|id|Name|New", &["Id"]);
        assert_eq!(plan.err(), Some(vec![unclear(Side::Second)]));
        let plan = self::plan("Id|Name|Price|Old", " PRICE|Id|New|name", &["id"]).expect("fits");
        assert_eq!(plan.key, [pair(0, 1)]);
        assert_eq!(plan.compared, [pair(1, 3), pair(2, 0)]);
        assert_eq!(plan.alone, [vec![3], vec![2]]);
    }

    fn unclear(side: Side) -> PlanProblem {
        PlanProblem::UnclearColumn {
            side,
            name: "Id".into(),
        }
    }

    #[test]
    fn names_that_differ_only_in_case_do_not_get_crossed() {
        let plan = plan("k|a|A", "k|A|a", &["k"]).expect("fits");
        assert_eq!(plan.compared, [pair(1, 2), pair(2, 1)]);
    }

    #[test]
    fn every_problem_is_named_at_once() {
        let problems = plan("Id|A", "Id|B", &["A", "X", "Id", "id"]).expect_err("does not fit");
        let unknown = |side, name: &str| PlanProblem::UnknownColumn {
            side,
            name: name.into(),
        };
        assert_eq!(
            problems,
            [
                unknown(Side::Second, "A"),
                unknown(Side::First, "X"),
                unknown(Side::Second, "X"),
                PlanProblem::RepeatedKey { name: "id".into() },
            ]
        );
        assert_eq!(plan("Id", "Id", &[]), Err(vec![PlanProblem::NoKey]));
    }
}
