# Changelog

What changed for the people who use Compare My Files, newest first.

## Unreleased

Nothing to download yet. The window and the page start and show their version, but they cannot compare
files.

- The command line compares two CSV files: `compare-my-files old.csv new.csv --key ID`. It says how
  many rows changed, how many are the same and how many only one of the files has. Rows are matched by
  the key, so their order does not matter, and columns by their names.
- Every difference says why it is there. The result lists what changed and what is only written
  differently, column by column, with the number of rows and an example: a number was rounded, zeros at
  the start got lost, a text was cut off, letters were damaged by the wrong encoding, there is a space
  nobody sees, or a Cyrillic letter that looks like a Latin one. When nothing explains a difference, it
  says that it is another value.
- You decide what is no difference: `--ignore-case` for Anna and ANNA, `--tolerance 0.01` for numbers
  that are close, and `--empty NULL` for a word that means an empty cell. The result offers them where
  they would help.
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
- When a column has another name in the second file, such as `Price` and `Cost`, the program notices that
  the values are the same and says in how many rows. `--same-column Price Cost` compares the two.
- A key that leads almost nowhere is called out, with a better one if there is one.
- It finds out by itself what separates the values and how the letters are saved, so a file from Excel
  in one language can be compared with a file from another program. When it had to guess, it says so.
  `--separator` and `--encoding` decide it for both files or for one of them.
- What was unusual in a file is named with its lines: empty rows, rows with too few or too many
  values, letters that could not be read, and quotation marks that got lost.
