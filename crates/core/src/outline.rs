//! What a value is apart from the way it is written, for finding rows that may belong together
//! before anybody knows how their columns are written.

use core::hash::{BuildHasher, Hasher};

use foldhash::fast::FixedState;

use crate::sample::hash;
use crate::{Cell, Plan, fold, value};

/// A number for the value in this cell, the same one for every way to write it, and 0 for an
/// empty cell. Some different values share one: 100 and 1000, or 3 April and 4 March.
pub fn outline(plan: &Plan, cell: Cell) -> u64 {
    if is_empty(plan, cell.text) {
        return 0;
    }
    let value = if plan.notation.exact {
        None
    } else {
        value::outline(cell)
    };
    value.unwrap_or_else(|| of_text(plan, cell.text)).max(1)
}

/// The two values this cell can have, almost always the same one twice. Two cells have the same
/// value when any of these is in both. An empty cell gives 0.
pub fn values(plan: &Plan, cell: Cell) -> [u64; 2] {
    if is_empty(plan, cell.text) {
        return [0; 2];
    }
    let hashes = if plan.notation.exact {
        None
    } else {
        value::hashes(cell)
    };
    let hashes = hashes.unwrap_or_else(|| [of_text(plan, cell.text); 2]);
    hashes.map(|hash| hash.max(1))
}

fn is_empty(plan: &Plan, cell: &str) -> bool {
    cell.trim().is_empty() || plan.allowed.is_empty_word(cell)
}

/// The same for texts that differ only in what does not count.
fn of_text(plan: &Plan, cell: &str) -> u64 {
    if plan.notation.exact {
        return hash(cell);
    }
    let mut hasher = FixedState::default().build_hasher();
    fold::hash(cell, plan.ignored(), &mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnPair, CompareSpec};

    #[test]
    fn a_value_has_one_outline_however_it_is_written() {
        let pair = ColumnPair {
            first: 0,
            second: 0,
        };
        let plan = Plan::of_lists(pair, &CompareSpec::default());
        let outline = |plan: &Plan, text| outline(plan, Cell::written(text));
        let values = |plan: &Plan, text| values(plan, Cell::written(text));
        for same in [
            &["1,234.50", "1 234,5", "1234.500", "1.234,50"][..],
            &["25/04/2026", "2026-04-25", "25.04.2026", "4/25/2026"],
            &["2026-04-03 10:00", "03.04.2026 10:00:00"],
            &["Anna  Nowak ", "Anna Nowak"],
            &["", " ", "\t"],
        ] {
            let first = outline(&plan, same[0]);
            assert!(same.iter().all(|text| outline(&plan, text) == first));
        }
        let mut all = [
            "",
            "1.5",
            "-1.5",
            "15.1",
            "2026-04-25",
            "2026-04-26",
            "Anna",
            "Anne",
            "a1",
            "a2",
        ]
        .map(|text| outline(&plan, text));
        all.sort_unstable();
        assert!(all.windows(2).all(|pair| pair[0] < pair[1]));
        let are_same = |one, other| {
            let [one, other] = [values(&plan, one), values(&plan, other)];
            one.iter().any(|value| other.contains(value))
        };
        for (one, other) in [
            ("1,234", "1234"),
            ("1,234", "1.234"),
            ("3/4/2026", "2026-04-03"),
            ("3/4/2026", "2026-03-04"),
            ("0.30000000000000004", "0,3"),
            ("", " "),
        ] {
            assert!(are_same(one, other), "{one} and {other}");
        }
        for (one, other) in [("1", "1000"), ("2026-04-03", "2026-03-04"), ("", "0")] {
            assert!(!are_same(one, other), "{one} and {other}");
        }
        let mut exact = plan;
        exact.notation.exact = true;
        assert_ne!(outline(&exact, "1.50"), outline(&exact, "1.5"));
        assert_ne!(values(&exact, "1.50"), values(&exact, "1.5"));
    }
}
