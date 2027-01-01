# <img src="apps/desktop/icons/icon.svg" alt="" width="44" align="top" /> Compare My Files - compare Excel files, CSV files or lists and see what really changed

A free tool that compares two lists, tables or documents, finds the differences and says **why** they
are there.

> **Early development.** The command line can already compare Excel workbooks (XLSX and XLSM), CSV files
> and lists, and say why they differ.
> The window and the page start, but they cannot compare anything yet. There is nothing to download.
> This page describes what is being built, and it will say so when the first version is ready.

## What it will do

Most comparison tools mark what is different and leave the rest to you. Compare My Files is meant to
answer the next question too: is it a real change, or only a space, a date written another way, or a
number saved as text?

- **Lists, CSV and Excel first.** Other tables and documents come later.
- **Reasons, not only colours.** Each difference says what kind it is, and only when the program has
  checked it.
- **Nothing skipped in silence.** Whatever could not be read or compared is counted and named.
- **A window, a page and a command line** with the same engine and the same results.
- **Your files stay as they are.** They are only read. A result goes to a new file.
- **Your files stay with you.** They are never sent anywhere, not even by the page: it does the
  comparing inside your browser.

It is free, for private and commercial use, under the GPL.

## Building it yourself

You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22.12 or newer. The right version
of the Rust compiler is installed on its own the first time you build. For the window you also need
what [Tauri lists for your system](https://v2.tauri.app/start/prerequisites/).

```
npm ci --ignore-scripts
```

| To get | Run |
|---|---|
| the command line | `cargo run -p compare-my-files -- --help` |
| the window | `npm run window` |
| the page | `npm run engine`, then `npm run dev:page` |

Before you send a change, run the same checks as the project does:

```
npm run engine
npm run check
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Where things are

| Folder | What is in it |
|---|---|
| `crates/core` | matching rows, comparing values, naming the reasons |
| `crates/formats` | reading files into tables |
| `crates/report` | writing a result as a report or a table |
| `crates/engine` | the one contract the window, the page and the command line use |
| `crates/guards` | tests that keep the code readable and the promises below true |
| `apps/cli`, `apps/desktop`, `apps/web` | the command line, the window, the engine for the page |
| `apps/ui` | the interface of the window and the page |
| `tests/files` | awkward and damaged files the readers are tested on, all of them made up |

## Keeping the code readable

This program is meant to be looked after for many years, so the rules for its code are checked and not
only agreed on. `crates/guards` refuses:

- a file or a type that has grown too big, and code that was copied instead of shared,
- modules that use each other in a circle, and crates that use a layer above them,
- public code nobody uses, notes such as "to do", and anything that is not in English,
- a new library, or a new way to the disk, the network or another program, that nobody wrote down.

The limits for a single function are in `clippy.toml` and `.oxlintrc.json`. A limit is not raised to
let a change in. The code is split instead.

## Security

How to report a problem in private, and what the program promises: [SECURITY.md](SECURITY.md).

## License

[GPL-3.0-only](LICENSE). Copyright © 2026 DonislawDev.
