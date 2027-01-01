//! The logical values of a sheet. It holds one as true or false and shows it as a word in the language
//! of the program, so the same sheet saved as text has `PRAWDA` or `WAHR` in the place of `TRUE`.

use crate::letters::visible;
use crate::{Cell, CellKind};

/// The words for true and for false with which spreadsheets in other languages write them. In
/// capital letters, as there.
const WORDS: [[&str; 2]; 16] = [
    ["TRUE", "FALSE"],
    ["VERDADERO", "FALSO"],
    ["VERDADEIRO", "FALSO"],
    ["VERO", "FALSO"],
    ["VRAI", "FAUX"],
    ["WAHR", "FALSCH"],
    ["WAAR", "ONWAAR"],
    ["PRAWDA", "FA\u{141}SZ"],
    ["PRAVDA", "NEPRAVDA"],
    ["IGAZ", "HAMIS"],
    ["SANT", "FALSKT"],
    ["SANN", "USANN"],
    ["SAND", "FALSK"],
    ["TOSI", "EP\u{c4}TOSI"],
    ["DO\u{11e}RU", "YANLI\u{15e}"],
    [
        "\u{418}\u{421}\u{422}\u{418}\u{41d}\u{410}",
        "\u{41b}\u{41e}\u{416}\u{42c}",
    ],
];

/// Whether both cells hold one logical value. At least one of them has to be known for it: in two
/// text files `true` and `TRUE` are nothing but words.
pub fn is_same(cells: [Cell; 2]) -> bool {
    if cells.iter().all(|cell| cell.kind != CellKind::Logical) {
        return false;
    }
    let [one, other] = cells.map(read);
    one.is_some() && one == other
}

fn read(cell: Cell) -> Option<bool> {
    let text = visible(cell.text);
    let is = |word: &str| lower(text).eq(lower(word));
    let [is_true, is_false] = [0, 1].map(|value| WORDS.iter().any(|words| is(words[value])));
    (is_true || is_false).then_some(is_true)
}

fn lower(text: &str) -> impl Iterator<Item = char> {
    text.chars().flat_map(char::to_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logical_value_has_a_word_in_every_language() {
        let logical = |text| Cell {
            text,
            kind: CellKind::Logical,
        };
        let is_true = |cell| is_same([logical("TRUE"), cell]);
        let is_false = |cell| is_same([cell, logical("FALSE")]);
        for word in [
            "TRUE",
            "true",
            " Prawda ",
            "WAHR",
            "\u{418}\u{421}\u{422}\u{418}\u{41d}\u{410}",
        ] {
            assert!(is_true(Cell::written(word)), "{word}");
            assert!(!is_false(Cell::written(word)), "{word}");
        }
        for word in ["False", "FA\u{141}SZ", "fa\u{142}sz", "Falso", "onwaar"] {
            assert!(is_false(Cell::written(word)), "{word}");
            assert!(!is_true(Cell::written(word)), "{word}");
        }
        for word in ["", "yes", "TRUE.", "TRUEFALSE", "1"] {
            assert!(
                !is_true(Cell::written(word)) && !is_false(Cell::written(word)),
                "{word}"
            );
        }
        assert!(!is_same([Cell::written("TRUE"), Cell::written("true")]));
    }
}
