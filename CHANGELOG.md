<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 06:02:28.638298
+ Revised: 	2026/12/25 02:49:51.328575
-->

# Changelog

All notable changes to metadata will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Fixed

- Fixed an update waiting behind an error box of Windows' when administrator permission is refused by a rule of the
  computer: metadata now says that permission wasn't given.

## [0.4.1] - 2026-12-24

The first release with what 0.4.0 lists: 0.4.0 was tagged but never published.

### Security

- Kept an administrator's update out of the download folder: it wrote its result there, where another program of the
  same user could have led the write elsewhere. It is now written beside the program.
- Read the download once in an administrator's update, and wrote the same bytes that were checked.

## [0.4.0] - 2026-12-24

### Added

- Added updating a copy in a folder only an administrator may write, such as the one installed for all users: Windows
  asks for permission, and metadata checks the download again before replacing itself.

### Changed

- Changed the Windows setup to propose installing for all users, into Program Files and the computer's `PATH`, which
  needs administrator permission; installing only for one user is still offered. A copy already installed keeps the way
  it was installed.
- Changed where the checks run: `packaging/ci.sh`, on the PC before each push. A release repeats only the tests on Linux
  and macOS.

### Fixed

- Fixed the Windows setup changing more of `PATH` than its own entry: uninstalling dropped empty entries and turned a
  plain-text `PATH` into an expandable one, and a `PATH` that couldn't be read was replaced.
- Fixed the real-terminal tests failing on a busy computer: they typed before the screen was drawn.

### Removed

- Removed Codeberg as a place for the code and releases: they are on GitHub and GitLab. What was already there stays,
  but is no longer updated.

### Security

- Updated `serde_json`: a deeply nested answer to the update check could crash the program (RUSTSEC-2026-0650).
- Updated `serde`, `sha2` and `pin-project-lite`, whose versions in use their authors had withdrawn, and `chrono`.

## [0.3.0] - 2026-11-30

### Added

- The Linux and macOS setup leaves an uninstaller, `~/.local/share/metadata/uninstall.sh`, so metadata can be removed
  after the setup file is deleted; the setup names it when it finishes.

## [0.2.0] - 2026-11-30

### Added

- `metadata --update` installs a newer release after asking (`--yes` doesn't ask), `--update check` says whether one
  is out, and `--update skip` stops offering the newest one until a newer release.
- Run in a terminal, metadata looks for a new release once a day and says so in one line on stderr;
  `check_automatically = false` turns that off. It never runs in hooks, pipes or scripts.
- A download is installed only when its minisign signature, by one of metadata's two release keys, names its
  version, file and BLAKE3 checksum, and the file matches both. Copies built from source never update themselves.
- The settings screen and `metadata --config` show `check_automatically` and `skipped_version`, and the screen checks
  for a new release from its `updates` row.
- `metadata-sign` makes the release keys, signs and checks release files and prints the release file names.
- `metadata --about` and the bottom of the settings screen name the build, the author, Breren, the license and
  where to find the source, releases, changes and issues; `docs/third-party-licenses.md` lists every crate metadata
  is built from, with its license, and a test keeps it in step with `Cargo.lock`.
- Setups for every system: a per-user Windows installer (no administrator; on `PATH`, a Start menu entry for the
  settings, listed in the installed apps, uninstalls cleanly and keeps the settings) and a `sh` setup for Linux and
  macOS that installs into `~/.local/bin` without sudo (`--uninstall` removes it). After an in-app update, an installed
  Windows copy corrects the version the installed apps list shows.
- Releases for Windows on ARM and for macOS (Intel and Apple silicon), built, tested and attested by a release workflow
  that runs on every tag and publishes a draft release.
- Releases carry a `.minisig` signature beside every file, and the README publishes both release keys.
- Inno Setup scripts (`.iss`) get `;` comment lines; `#` there starts a preprocessor line.

### Changed

- The label column of `metadata --config` and the settings screen is two characters wider, to fit
  `check_automatically`.

### Fixed

- On Linux and macOS, a file standing where the settings folder goes no longer stops `metadata --config edit`
  before it can say what is wrong.

## [0.1.0] - 2026-11-29

### Added

- The four commands of metadatos, rewritten in Rust: `-v` shows a header, `-c` creates one, `-m` updates its Revised
  time and `-d` deletes it, for `.py`, `.pyw`, `.sh`, `.bash`, `.rs`, `.md` and, with `#` comments, any other file.
  New headers for Python, shell scripts and other `#` files are byte for byte the ones metadatos wrote.
- More file types: C, C++, C#, Java, Kotlin, Go, Swift, JavaScript, TypeScript, PHP, CSS, SQL and the rest of the
  `/* */` family, HTML, XML and SVG (`<!-- -->`), PowerShell, Lua, Haskell, Julia, Nim and the Lisps (each in its
  own block comment), INI (`;`), TeX and Erlang (`%`), batch files (`::`), Vim script, Visual Basic and Python
  stubs. A first line that must stay first (`<?xml`, `<?php`, `@charset`, `@echo off`) stays above the header, and
  JSON, which has no comments, is refused instead of broken.
- Where the language has block comments, the header is one block comment instead of a run of line comments.
- The help lists the supported file types, grouped by how the header is written.
- `-V` (or `--version`) prints the version, as `metadata X.Y.Z`.
- The author of new headers is asked for on the first `-c` in a terminal and saved in the user's settings file
  (`%APPDATA%\metadata\config.toml` on Windows, `~/.config/metadata/config.toml` elsewhere); `--set-author` changes
  it, `--author` shows it, `METADATA_AUTHOR` overrides it. metadatos always wrote the same fixed author.
- `metadata --repo-git-identity on` names a repository's own git `user.name` and `user.email` (from its
  `.git/config`) ahead of the saved author; `--author <file>` shows which author a file would get.
- `metadata --config` shows every setting, its value and the settings file's path, and points out lines that set
  nothing (typos, repeats). `metadata --config edit text` opens a copy in `$VISUAL` or `$EDITOR` (Notepad on Windows,
  `vi` elsewhere) and saves it over the settings only if it reads correctly; a mistake is shown and the copy reopened.
- `metadata --config edit` opens a settings screen in the terminal: every setting on its own row (the author's
  name and e-mail on two), edited in place, saved with `s` or Ctrl+S, only the changed lines rewritten. The new
  `config_editor` setting (`"tui"` or `"text"`) chooses between it and the text editor, and `--config edit tui|text`
  chooses for one run.
- `-m` adds the current author to the Authors line when they aren't on it yet (matched by e-mail).
- Files are replaced atomically (temporary file, then rename), keeping their permissions and following symbolic
  links; a read-only file is refused.

### Changed

- `.rs` headers are a `/* … */` block and `.md` headers a `<!-- … -->` block. A header in an older shape (as
  metadatos wrote it: `//` or `[//]: #` lines, or the `#` lines it gave every type it didn't know) is still read, and
  the first `-m` rewrites it in the current shape, keeping its Authors and Created.
- The default shebang for `.sh` is `#!/bin/sh` (metadatos wrote `#! /bin/sh`).
- Running `-c` on a file that already has a header leaves it unchanged and says so; `-d` on a file without one says
  so too.
- `-m` on a file without a header fails with exit code 1 instead of rewriting the file unchanged.

### Fixed

- A script's own shebang stays on line 1; the type's default is added only when there is none.
- Files keep their line endings (LF or CRLF), BOM and missing final newline instead of turning CRLF on Windows.
- `-c` on a Python file with a module docstring puts the fields into it instead of adding a second docstring.
- `-d` removes the header's separators and blank line too, so create then delete gives back the original file.
- A missing, unreadable or non-UTF-8 file gives an error message instead of a traceback, and is never written.
