# Changelog

What changed for the people who use Compare My Files, newest first.

## Unreleased

Nothing to download yet. The window and the page start and show their version, but they cannot compare
files.

- The command line compares two CSV files: `compare-my-files old.csv new.csv --key ID`. It says how
  many rows changed, how many are the same and how many only one of the files has. Rows are matched by
  the key, so their order does not matter, and columns by their names. For now it reads commas and
  UTF-8 only, and `1.0` and `1` count as different.
