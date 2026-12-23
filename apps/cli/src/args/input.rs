//! What the person says about how the files are written.

use compare_engine::{Encoding, InputSpec, can_separate};

use super::{Mistake, SEPARATOR};

/// Signs that are hard to type, or that a terminal takes for itself.
pub const SIGNS: [(&str, u8); 5] = [
    ("comma", b','),
    ("semicolon", b';'),
    ("tab", b'\t'),
    ("pipe", b'|'),
    ("space", b' '),
];

/// Takes `VALUE` for both files, and `first=VALUE` or `second=VALUE` for one of them.
pub fn set(inputs: &mut [InputSpec; 2], option: &'static str, given: &str) -> Result<(), Mistake> {
    let (files, value) = match given.split_once('=') {
        Some(("first", value)) => (0..1, value),
        Some(("second", value)) => (1..2, value),
        _ => (0..2, given),
    };
    let wrong = || Mistake::WrongValue {
        option,
        given: value.to_owned(),
    };
    for spec in &mut inputs[files] {
        let was_given = if option == SEPARATOR {
            let sign = separator(value).ok_or_else(wrong)?;
            spec.separator.replace(sign).is_some()
        } else {
            let encoding = Encoding::named(value).ok_or_else(wrong)?;
            spec.encoding.replace(encoding).is_some()
        };
        if was_given {
            return Err(Mistake::Twice { option });
        }
    }
    Ok(())
}

fn separator(value: &str) -> Option<u8> {
    let named = SIGNS.iter().find(|(name, _)| *name == value);
    match (named, value.as_bytes()) {
        (Some((_, sign)), _) => Some(*sign),
        // This is how many other programs want it.
        (None, b"\\t") => Some(b'\t'),
        (None, &[sign]) if can_separate(sign) => Some(sign),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::ENCODING;

    #[test]
    fn a_value_is_for_both_files_or_for_one() {
        let mut inputs = [InputSpec::default(); 2];
        assert_eq!(set(&mut inputs, SEPARATOR, "first=semicolon"), Ok(()));
        assert_eq!(set(&mut inputs, SEPARATOR, "second=="), Ok(()));
        assert_eq!(
            inputs.map(|input| input.separator),
            [Some(b';'), Some(b'=')]
        );
        assert_eq!(set(&mut inputs, ENCODING, "cp1250"), Ok(()));
        assert_eq!(inputs[0].encoding, inputs[1].encoding);
        assert_eq!(inputs[0].encoding, Encoding::named("windows-1250"));
        let twice = Err(Mistake::Twice { option: ENCODING });
        assert_eq!(set(&mut inputs, ENCODING, "second=utf-8"), twice);
    }

    #[test]
    fn what_cannot_separate_is_refused() {
        for (value, sign) in [("\\t", b'\t'), ("\t", b'\t'), ("|", b'|'), ("tab", b'\t')] {
            assert_eq!(separator(value), Some(sign), "{value:?}");
        }
        for value in ["", "x", "5", "\"", "\n", ";;", "Tab key", "\u{A6}"] {
            assert_eq!(separator(value), None, "{value:?}");
        }
    }
}
