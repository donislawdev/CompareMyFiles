//! Why a file could not be read.

use std::io;
use std::path::Path;

use compare_engine::{Kind, ReadProblem};

use super::{FILES, command, list, sign, visible};
use crate::args::{HEADER_ROW, LIST, SEPARATOR};
use crate::closest::closest;

/// The system answers in its own language, so our sentence goes first.
pub fn not_opened(name: &str, file: &Path, error: &io::Error) -> String {
    let reason = if file.is_dir() {
        "it is a folder. Give two files"
    } else {
        match error.kind() {
            io::ErrorKind::NotFound => "there is no such file. Check the name and the folder",
            io::ErrorKind::PermissionDenied => {
                "the system does not allow it. Check who may read it"
            }
            io::ErrorKind::OutOfMemory => "it does not fit in memory",
            _ => "the system refused. If another program uses it, close that program",
        }
    };
    let system = visible(&error.to_string());
    format!("error: cannot open '{name}': {reason}.\n  The system says: {system}")
}

pub fn changed(name: &str) -> String {
    format!(
        "error: cannot read '{name}': it changed while it was being read. Run the comparison again \
         when no other program writes to it."
    )
}

pub fn not_read(name: &str, file: usize, problem: &ReadProblem) -> String {
    let side = FILES[file];
    let reason = match problem {
        ReadProblem::Empty => format!(
            "it is empty. Give a file with a header and rows, or add {LIST} if it is a list without \
             any item"
        ),
        ReadProblem::UnclearSeparator { first, second } => {
            let (first, second) = (sign(*first), sign(*second));
            format!(
                "both {first} and {second} could stand between its values. Say which one it is, \
                 for example {SEPARATOR} {side}={first}"
            )
        }
        ReadProblem::UnclosedQuote { line } => format!(
            "the quotation mark opened in line {line} is never closed, so the rest of the file \
             would be one value. Close it, or write a mark that belongs to the value twice"
        ),
        ReadProblem::NoHeader { line, next } => match next {
            Some(next) => format!(
                "{HEADER_ROW} {line} points to a row without names of columns. The next row with \
                 values is {next}. If the names are there, write {HEADER_ROW} \
                 {side}={next}"
            ),
            None => format!(
                "{HEADER_ROW} {line} points to a row without names of columns, and there are no \
                 values below it. Give the number of the row with the names"
            ),
        },
        ReadProblem::TooLarge => "it is too large. One column can have up to 4 GB of text, all \
             texts of a workbook up to 1 GB, and a table up to 500 million cells"
            .to_owned(),
        ReadProblem::Unsupported(kind) => unsupported(*kind),
        ReadProblem::CutOff => {
            "its end is missing, so it was probably not copied or downloaded to \
             the end. Get this file again"
                .to_owned()
        }
        ReadProblem::Damaged { part } => {
            let part = part
                .as_deref()
                .map(|part| format!(" in '{}'", visible(part)));
            format!(
                "it is damaged{}. If another program can still open it, save it there as a new file \
                 and compare that one",
                part.unwrap_or_default()
            )
        }
        ReadProblem::MissingPart { part } => format!(
            "it is damaged: '{}' should be in it and is not. If another program can still open it, \
             save it there as a new file and compare that one",
            visible(part)
        ),
        ReadProblem::Locked => "it is locked with a password. Open it in Excel, save a copy \
             without the password and compare that copy"
            .to_owned(),
        ReadProblem::UnclearSheet { sheets } => unclear_sheet(file, sheets),
        ReadProblem::NoSuchSheet { name, sheets } => no_such_sheet(name, sheets),
        ReadProblem::NotAList { columns } => format!(
            "it has values in {columns} columns, and a list has only one. Leave out {LIST} to \
             compare it as a table"
        ),
    };
    format!("error: cannot read '{name}': {reason}.")
}

fn unsupported(kind: Kind) -> String {
    let kind = match kind {
        Kind::Packed => "a packed file, like ZIP, and not a workbook",
        Kind::OldExcel => "an old Office file, like XLS",
        Kind::BinaryWorkbook => "a binary workbook of Excel (XLSB)",
        Kind::OpenSpreadsheet => "an OpenDocument spreadsheet, like ODS",
        Kind::Document => "a text document, not a table",
        Kind::Slides => "a presentation, not a table",
        Kind::Pdf => "a PDF",
        Kind::Markup => "a web page or XML, whatever its name says",
        Kind::NotText => "not a text, or it is badly damaged",
    };
    format!(
        "it is {kind}. This version reads XLSX, XLSM and CSV, so save the table as one of them first"
    )
}

fn unclear_sheet(file: usize, sheets: &[String]) -> String {
    let example = sheets.first().map_or("", String::as_str);
    format!(
        "more than one of its sheets has values: {}. Say which one to compare, for example {}",
        list(sheets.iter().map(String::as_str)),
        command::sheet(file, example)
    )
}

fn no_such_sheet(name: &str, sheets: &[String]) -> String {
    let hint = closest(name, sheets.iter().map(String::as_str))
        .map(|meant| format!(" Did you mean '{}'?", visible(meant)));
    format!(
        "it has no sheet '{}'.{} Its sheets are: {}",
        visible(name),
        hint.unwrap_or_default(),
        list(sheets.iter().map(String::as_str))
    )
}
