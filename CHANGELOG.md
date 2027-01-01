# Changelog

What changed for the people who use Compare My Files, newest first.

## Unreleased

Nothing to download yet. The window and the page start and show their version, but they cannot compare
files.

- The command line compares two CSV files: `compare-my-files old.csv new.csv --key ID`. It says how
  many rows changed, how many are the same and how many only one of the files has. Rows are matched by
  the key, so their order does not matter, and columns by their names.
- Excel workbooks can be compared too, XLSX and XLSM, with each other or with a CSV file:
  `compare-my-files may.xlsx june.csv`. The values are compared, not the colours or the widths. A date is a
  date however it is shown, and a number is the one in the cell, not the rounded one you see.
- When more than one sheet has values, the program lists the sheets and asks you to choose with `--sheet May`.
  Two sheets of one workbook can be compared as well: `--sheet first=May --sheet second=June`.
- What is easy to miss in a workbook is named with its place: hidden sheets, rows and columns, merged cells,
  and formulas saved without their results.
- A number that is saved as text in one of the workbooks is said by its name. So is the `TRUE` of a workbook
  next to the word that Excel has for it in another language, such as `PRAWDA` or `WAHR`.
- Times without a day are compared as times, so `3:30 PM` and `15:30` are the same.
- It compares two lists as well: `compare-my-files invited.txt came.txt`. You see which items are only in
  the first list, only in the second one, in both, and which are repeated and how many times. The order
  does not matter, and neither do capital letters or a space after an item. An item that repeats a
  different number of times is a difference.
- `--items first` writes only the items of one group, one in each line, ready to be pasted somewhere else.
  The other groups are `second`, `both` and `repeated`. `--list` is for lists that look like a table, such
  as names with a comma inside.
- A hyphen in place of a file means standard input, so you can paste a list or take it from another
  program: `compare-my-files old.txt -`.
- Every difference says why it is there. The result lists what changed and what is only written
  differently, column by column, with the number of rows and an example: a number was rounded, zeros at
  the start got lost, a text was cut off, letters were damaged by the wrong encoding, there is a space
  nobody sees, or a Cyrillic letter that looks like a Latin one. When nothing explains a difference, it
  says that it is another value.
- You decide what is no difference: `--ignore-case` for Anna and ANNA, `--ignore-zeros` for 007 and 7,
  `--tolerance 0.01` for numbers that are close, and `--empty NULL` for a word that means an empty cell.
  The result offers them where they would help.
- The same number or date written in two ways is not a difference: `1 234,50 PLN` and `1234.5`, `5%` and
  `0.05`, `03.04.2026` and `2026-04-03`. Neither is an extra space or another kind of dash. Such rows
  have a count of their own. With `--exact` they count as changed.
- `1,234` and `03/04/2026` can each mean two things. The program looks at the whole column, and then at
  the rest of the file, to see which one is meant. When they do not show it and the result depends on it,
  it asks you to add `--decimal` or `--dates`, and does not guess.
- Codes such as `007` or `00-123` are not taken for numbers, so a lost zero is still a change.
- `--key` is not needed any more. The program finds the column that says which rows belong together, tells
  you which one it chose and how to set it for good. When no column is good enough it asks you, and does
  not compare the wrong rows.
- Tables in which no column tells the rows apart, such as a bank statement, can be compared too. Add
  `--in-order`, and rows are matched by the order they stand in. One row more or one row less does not
  spoil the rest, also when it changes the balance in every row below. The result says how many rows only
  moved to another place, and when it is not sure which rows belong together.
- The names of the columns do not have to be in the first row. For a report with a title above the table
  there is `--header-row 4`, and `--header-row none` is for a file without any names: its columns are called
  A, B, C, as in Excel, and its first row is compared too. When a file looks like one of these, the result
  says so and gives the option to add.
- `--ignore-column "Last changed"` leaves a column out, so it is not a difference any more. The result names
  every column that was left out.
- When a column has another name in the second file, such as `Price` and `Cost`, the program notices that
  the values are the same and says in how many rows. `--same-column Price Cost` compares the two.
- A key that leads almost nowhere is called out, with a better one if there is one.
- A space nobody sees in a key does not part two rows any more. When keys differ only in capital letters
  or in zeros at the start, the rows are not matched, but the result says how many there are and which
  option matches them.
- Rows that have the same key are paired by their values first, also when a value is written differently,
  such as `1.50` and `1.5`.
- Ctrl+C ends the program with the code 130 on Windows too, as it does on Linux and macOS.
- It finds out by itself what separates the values and how the letters are saved, so a file from Excel
  in one language can be compared with a file from another program. When it had to guess, it says so.
  `--separator` and `--encoding` decide it for both files or for one of them.
- What was unusual in a file is named with its lines: empty rows, rows with too few or too many
  values, letters that could not be read, and quotation marks that got lost.
