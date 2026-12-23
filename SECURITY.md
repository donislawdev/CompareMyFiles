# Security policy

## Supported versions

Compare My Files is in early development and has no release yet. Security fixes are made on `main`.

## Reporting a vulnerability

**Please do not open a public issue for a security problem.** It would tell everybody about the flaw
before there is anything to update to.

Open the **Security** tab of this repository on GitHub and choose **Report a vulnerability**. The
report stays private until a fix is available. Please include:

- what `compare-my-files --version` prints, and your operating system and browser,
- whether you used the window, the page or the command line,
- the smallest steps that show the problem. If a file is needed, please make one up instead of sending
  a real one with somebody's data.

This is a one-person project. Reports are read and answered, but an answer may take days.

## What the program promises

- **It sends nothing.** There is no telemetry, no update check and no account. The page downloads its
  own files when you open it and nothing after that, and its rules forbid the browser to contact any
  other address. `deny.toml` keeps libraries that talk to the network out of the programs, and a test
  looks into the built command line to see that it has no way to open a connection.
- **On Windows it also stops WebView2.** That is the part of Windows the window is drawn with, and on its
  own it asks a Microsoft address for settings at every start. Compare My Files starts it in a way that
  leaves it unable to find any address. Windows updates WebView2 by itself, apart from this program.
- **It never changes the files you compare.** They are opened for reading only. Every use of the disk is
  written down in `crates/guards/tests/reach.rs`, and a test refuses any other.
- **The window loads only its own files.** It may not open a page from the web, read files on its own
  or run other programs.

A way around any of these is a security problem, even a small one. So is a file that makes the program
crash, hang or take unlimited memory when it is opened.

A wrong result of a comparison is an important bug, but not a security problem. Please report it as an
ordinary issue.
