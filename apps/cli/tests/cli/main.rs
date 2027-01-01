//! The built program, asked the way a person or a script asks it.

mod causes;
mod headers;
mod in_order;
mod interrupt;
mod lists;
mod plan;
mod program;
mod sheets;
mod support;
mod values;

/// How the tests of the engine make a workbook.
#[path = "../../../../crates/engine/tests/engine/workbook.rs"]
mod workbook;
