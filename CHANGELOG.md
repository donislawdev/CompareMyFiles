# Changelog

What changed for the people who use Compare My Files, newest first.

## Unreleased

Nothing to download yet. The window and the page start and show their version, but they cannot compare
files.

- The command line compares two CSV files: `compare-my-files old.csv new.csv --key ID`. It says how
  many rows changed, how many are the same and how many only one of the files has. Rows are matched by
  the key, so their order does not matter, and columns by their names. For now `1.0` and `1` count as
  different.
- It finds out by itself what separates the values and how the letters are saved, so a file from Excel
  in one language can be compared with a file from another program. When it had to guess, it says so.
  `--separator` and `--encoding` decide it for both files or for one of them.
- What was unusual in a file is named with its lines: empty rows, rows with too few or too many
  values, letters that could not be read, and quotation marks that got lost.
