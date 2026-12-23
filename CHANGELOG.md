# Changelog

What changed for the people who use Compare My Files, newest first.

## Unreleased

Nothing to download yet. The window and the page start and show their version, but they cannot compare
files.

- The command line compares two CSV files: `compare-my-files old.csv new.csv --key ID`. It says how
  many rows changed, how many are the same and how many only one of the files has. Rows are matched by
  the key, so their order does not matter, and columns by their names. For now `1.0` and `1` count as
  different.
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
