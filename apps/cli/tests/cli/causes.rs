//! What a person is told about why the values differ, and what can be done about it.

use crate::support::{folder, offered, run_in, run_with};

const FILES: [&str; 2] = ["a.csv", "b.csv"];

/// The two lists of causes, without what stands above and below them.
fn causes(said: &str) -> &str {
    let start = said
        .find("\nWhat changed")
        .or_else(|| said.find("\nOnly written"));
    let rest = &said[start.expect("a list of causes")..];
    let end = ["\nA row can have", "\nNo differences", "\nNotes"];
    let end = end.iter().filter_map(|end| rest.find(end)).min();
    rest[..end.unwrap_or(rest.len())].trim()
}

#[test]
fn every_difference_says_why_it_is_there() {
    let first = "Id,Name,Price,City,Code\n\
        1,Anna Nowak,19.987,\u{141}\u{F3}d\u{17A},007\n\
        2,Jan Lis,20.004,Kod,5\n\
        3,Ewa,3.5,Gda\u{144}sk,A1\n";
    let second = "Id,Name,Price,City,Code\n\
        1,Anna\u{A0}Nowak,19.99,\u{141}\u{F3}d\u{17A},7\n\
        2,JAN LIS,20.00,K\u{43E}d,5.0\n\
        3,Ewa ,4.5,,A1\n";
    let folder = folder(
        "why",
        &[("a.csv", first.as_bytes()), ("b.csv", second.as_bytes())],
    );
    let said = run_in(&folder, &["a.csv", "b.csv", "--key", "Id"]);
    let expected = "\
What changed
  'Price' in 2 rows: rounded in the second file, such as '19.987' and '19.99'
    To count numbers this close as the same in every column, add --tolerance 0.005
  'Name' in 1 row: a difference in capital letters, such as 'Jan Lis' and 'JAN LIS'
    To ignore capital letters in every column, add --ignore-case
  'Price' in 1 row: another value, such as '3.5' and '4.5'
  'City' in 1 row: a Cyrillic or Greek letter that looks like a Latin one in the second file, \
such as 'Kod' and 'K<U+043E>d'
  'City' in 1 row: no value in the second file, such as 'Gda\u{144}sk' and ''
  'Code' in 1 row: zeros at the start only in the first file, such as '007' and '7'
    To ignore zeros at the start in every column, add --ignore-zeros
  'Code' in 1 row: the same number or date written in another way, such as '5' and '5.0'
    This was compared as text, because the column also has '007' in line 2 of 'a.csv'

Only written differently
  'Name' in 1 row: a space before or after the value in the second file, such as 'Ewa' and 'Ewa '
  'Name' in 1 row: a tab or a special space in the second file, such as 'Anna Nowak' and \
'Anna<U+00A0>Nowak'";
    assert_eq!(causes(&said.out), expected);
    assert_eq!(said.code, 1);
}

/// Everything the program offers is run, and it does what the sentence says.
#[test]
fn an_offered_option_makes_the_cause_no_difference() {
    let one = |name, text: &str| (name, format!("Id,X\n1,{text}\n2,{text}\n"));
    for (test, first, second, option) in [
        ("case", "Anna", "ANNA", "--ignore-case"),
        ("case and space", "Anna", "ANNA ", "--ignore-case"),
        ("null", "NULL", "", "--empty NULL"),
        ("two words", "N/A", "-", "--empty \"N/A\" --empty=\"-\""),
        ("hyphens", "", "--", "--empty=\"--\""),
        ("rounded", "19.9871", "19.99", "--tolerance 0.005"),
        ("rounded to whole", "19.5", "20", "--tolerance 0.5"),
    ] {
        let files = [one("a.csv", first), one("b.csv", second)];
        let files = files
            .each_ref()
            .map(|(name, text)| (*name, text.as_bytes()));
        let folder = folder(test, &files);
        let key = ["--key", "Id"].map(str::to_owned).to_vec();
        let said = run_with(&folder, FILES, std::slice::from_ref(&key));
        assert_eq!(said.code, 1, "{test}\n{}", said.out);
        assert!(
            said.out.contains(&format!(", add {option}\n")),
            "{test}\n{}",
            said.out
        );
        let mut options = offered(&said.out);
        assert_eq!(options.len(), 1, "{test}\n{}", said.out);
        options.push(key);
        let said = run_with(&folder, FILES, &options);
        assert_eq!(
            (said.code, said.err.as_str()),
            (0, ""),
            "{test}\n{}",
            said.out
        );
        // Letter by letter nothing of it can be asked for, so nothing is offered.
        let exact = [vec!["--exact".to_owned()], options.remove(1)];
        let said = run_with(&folder, FILES, &exact);
        assert_eq!(said.code, 1, "{test}\n{}", said.out);
        assert!(offered(&said.out).is_empty(), "{test}\n{}", said.out);
    }
}

/// A word from a file can hold a command, and the program must not hand it over to be copied.
#[test]
fn only_words_that_are_safe_in_a_terminal_are_offered() {
    let files: [(&str, &[u8]); 2] = [
        ("a.csv", b"Id,X\n1,<null>\n2,\\N\n"),
        ("b.csv", b"Id,X\n1,\n2,\n"),
    ];
    let said = run_in(
        &folder("unsafe", &files),
        &["a.csv", "b.csv", "--key", "Id"],
    );
    let hint = "add --empty with this word, written the way your terminal wants it";
    assert!(said.out.contains(hint), "{}", said.out);
    assert!(said.out.contains("such as '<null>' and ''"), "{}", said.out);
}

#[test]
fn a_long_text_is_shown_where_it_differs() {
    let long = |sign: &str| format!("Id,X\n1,{}{sign}{}\n", "a".repeat(500), "b".repeat(500));
    let (first, second) = (long("1"), long("2"));
    let files = [("a.csv", first.as_bytes()), ("b.csv", second.as_bytes())];
    let said = run_in(&folder("long", &files), &["a.csv", "b.csv", "--key", "Id"]);
    let line = causes(&said.out).lines().last().expect("one cause");
    assert!(line.contains("a1b") && line.contains("a2b"), "{line}");
    assert!(line.len() < 200, "{line}");
}
