//! Options that say how to read a kind of file that was not given.

use compare_engine::{Form, InputSpec, Layout};

use crate::args::{ENCODING, SEPARATOR, SHEET};

/// Every option that changes nothing in the file it was given for, with the place of that file.
///
/// A value for both files is right when one of them can use it: a workbook next to a text.
pub fn useless(inputs: &[InputSpec; 2], layouts: [&Layout; 2]) -> Vec<(&'static str, usize)> {
    let [first, second] = inputs;
    let is_sheet = layouts.map(|layout| matches!(layout.form, Form::Sheet { .. }));
    let is_text = is_sheet.map(|is_sheet| !is_sheet);
    let one = |given: [bool; 2], is_same: bool, can_use: [bool; 2]| {
        let is_useless = move |file: usize| {
            let is_for_other = is_same && can_use[1 - file];
            given[file] && !can_use[file] && !is_for_other
        };
        [0, 1].into_iter().filter(move |&file| is_useless(file))
    };
    let sheets = [first, second].map(|input| input.sheet.is_some());
    let separators = [first, second].map(|input| input.separator.is_some());
    let encodings = [first, second].map(|input| input.encoding.is_some());
    let mut all = Vec::new();
    all.extend(one(sheets, first.sheet == second.sheet, is_sheet).map(|file| (SHEET, file)));
    all.extend(
        one(separators, first.separator == second.separator, is_text).map(|file| (SEPARATOR, file)),
    );
    all.extend(
        one(encodings, first.encoding == second.encoding, is_text).map(|file| (ENCODING, file)),
    );
    all
}
