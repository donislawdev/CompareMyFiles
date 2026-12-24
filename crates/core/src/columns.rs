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
    ignored: [Vec<usize>; 2],
    notation: Notation,
    allowed: Allowed,
}

impl Columns {
    /// # Errors
    /// Every reason why these settings do not fit these files, not only the first one.
    pub fn new(tables: [&Table; 2], spec: &CompareSpec) -> Result<Self, Vec<PlanProblem>> {
        let mut problems = Vec::new();
        let given = given_pairs(tables, &spec.same_columns, &mut problems);
        let ignored = ignored_columns(tables, &spec.ignored_columns, &mut problems);
        let left = |side: Side| -> Vec<usize> {
            let (table, ignored) = (tables[side.index()], &ignored[side.index()]);
            let is_free = |c: &usize| {
                !table.is_blank(*c)
                    && !ignored.contains(c)
                    && given.iter().all(|p| p.of(side) != *c)
            };
            (0..table.names().len()).filter(is_free).collect()
        };
        let (mut pairs, alone) = pair_by_name(tables, left(Side::First), left(Side::Second));
        let key = key_columns(tables, &given, spec.rows.key(), &mut problems);
        pairs.extend(&given);
        for pair in given.iter().chain(&key) {
            let is_ignored = |side: &Side| ignored[side.index()].contains(&pair.of(*side));
            if let Some(side) = Side::BOTH.into_iter().find(is_ignored) {
                let name = tables[side.index()].names()[pair.of(side)].clone();
                let problem = PlanProblem::IgnoredColumn { name };
                if !problems.contains(&problem) {
                    problems.push(problem);
                }
            }
        }
        if pairs.is_empty() && problems.is_empty() {
            if have_one_name(tables, &ignored) {
                problems.push(PlanProblem::NothingLeft);
            } else if spec.rows == RowsBy::Order {
                problems.push(PlanProblem::NothingInCommon);
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        pairs.sort_unstable_by_key(|p| p.first);
        Ok(Self {
            key,
            pairs,
            alone,
            ignored,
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
            ignored: self.ignored,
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

/// The columns to leave out of each file. A name has to be in at least one of them, and giving it
/// twice changes nothing.
fn ignored_columns(
    tables: [&Table; 2],
    names: &[String],
    problems: &mut Vec<PlanProblem>,
) -> [Vec<usize>; 2] {
    let mut ignored = [Vec::new(), Vec::new()];
    for name in names {
        let found = Side::BOTH.map(|side| find(tables[side.index()], name, side));
        let is_known = found.iter().any(Result::is_ok);
        for (columns, found) in ignored.iter_mut().zip(found) {
            match found {
                Ok(column) if columns.contains(&column) => {}
                Ok(column) => columns.push(column),
                Err(PlanProblem::UnknownColumn { .. }) if is_known => {}
                Err(problem) => problems.push(problem),
            }
        }
    }
    ignored
        .iter_mut()
        .for_each(|columns| columns.sort_unstable());
    ignored
}

/// Whether a column of the first file and one of the second, among these, have the same name.
fn have_one_name([first, second]: [&Table; 2], columns: &[Vec<usize>; 2]) -> bool {
    let is_in_second = |name: &String| {
        let mut names = columns[1].iter().map(|&column| &second.names()[column]);
        names.any(|other| is_same_name(name, other))
    };
    let mut names = columns[0].iter().map(|&column| &first.names()[column]);
    names.any(is_in_second)
}

/// The key by the names of its columns.
fn key_columns(
    tables: [&Table; 2],
    given: &[ColumnPair],
    names: &[String],
    problems: &mut Vec<PlanProblem>,
) -> Vec<ColumnPair> {
    let mut key: Vec<ColumnPair> = Vec::new();
    for name in names {
        match key_column(tables, given, name) {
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
    key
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
mod tests;
