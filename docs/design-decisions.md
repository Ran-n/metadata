<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:17.288884
+ Revised: 	2026/11/29 16:06:32.282923
-->

# Design decisions

[README](../README.md) · **Design decisions**

## 1. One crate, layers as modules

**Decision.** `metadata` is a single Cargo package with a library (`src/lib.rs`) and a thin binary (`src/main.rs`).
The layers are top-level modules:

```
src/
├── main.rs        hands the arguments, the environment, the terminal, the editor and the screen to app::run
├── lib.rs         declares the layers
├── app.rs         composition root: runs the command, writes output and errors
├── app/
│   ├── context.rs     what a command may use: environment, prompt, text editor, settings screen
│   ├── failure.rs     every error and its message
│   ├── settings.rs    the author of new headers: found, asked for, set, shown
│   └── settings/
│       ├── file.rs        --config, and which editor --config edit opens
│       └── file/
│           ├── screen.rs      --config edit on the settings screen
│           └── text.rs        --config edit in a text editor, through a checked copy
├── cli.rs         flags, their meaning and the help text
├── cli/
│   ├── file_types.rs  the help's list of file types, grouped by comment style
│   ├── form.rs        the settings screen's state and what each key does (no terminal)
│   ├── form/
│   │   ├── field.rs       the rows: label, help line, value
│   │   └── line.rs        a one-line text input
│   └── tui.rs         draws the form with ratatui and feeds it the terminal's keys
├── model.rs       headers, file types and settings as pure text rules
├── model/
│   ├── text.rs        a file's lines, each with its own line break; BOM; final newline
│   ├── filetype.rs    extension → header style, default shebang and the first line kept on top
│   ├── header.rs      the fields, the Format trait, shebang rules, the Authors list
│   ├── header/
│   │   ├── block.rs       one block comment (`/* */`, `<!-- -->`, …)
│   │   ├── comment.rs     a block of line comments (`#`, `;`, …, and metadatos' `//` and `[//]: #`)
│   │   ├── docstring.rs   the Python module-docstring format
│   │   └── legacy.rs      a type whose header changed shape: old headers read, then upgraded
│   ├── author.rs      which source names the author
│   ├── config.rs      the settings keys: read, rewrite, the template
│   ├── config/
│   │   ├── ignored.rs     lines that set nothing
│   │   └── syntax.rs      the TOML subset
│   └── gitconfig.rs   a repository's [user] from its .git/config text
├── platform.rs    environment variables, the settings file's place, the local time
└── platform/
    ├── files.rs       reading, atomic replace, new files
    ├── git.rs         finding a file's repository and its config files
    ├── editor.rs      running the user's text editor
    └── terminal.rs    asking a question in the terminal
tests/
├── cli.rs, golden.rs (+ golden/)    the real binary; -c output pinned byte for byte, metadatos' files read
├── comment_header.rs, docstring_header.rs, text.rs, properties.rs, authors_list.rs    the header rules
├── file_types.rs      block and line comments, first lines kept on top, JSON refused
├── older_headers.rs   headers in metadatos' shapes: read, then rewritten in the current one
├── app.rs, author.rs, settings.rs, repo_identity.rs, gitconfig.rs    the author and the settings file
├── config_command.rs, config_editor.rs    --config, and --config edit text
├── form.rs, tui.rs, config_screen.rs      the settings screen: state, drawing, saving
├── real_terminal.rs   the binary in a real pseudo-terminal: the screen and the first-run question
├── replace.rs, terminal.rs                atomic writes; the question's input and output
├── support/           helpers shared by several test files
└── layers.rs          checks which layer uses which
```

A layer that grows past one file becomes a folder beside its file (`model.rs` + `model/header.rs`), never `mod.rs`.

**Dependency direction.** `app` uses every layer; `cli` uses `model`; `model` uses only itself and no
operating-system API; `platform` uses no other layer (only the standard library and `chrono` for the local time).
The settings screen is UI, so it lives in `cli` (the CLI's `ui` layer) and never uses `app`: `app` hands it the
settings and a save function, and gets nothing else back.
The settings file is split the same way: `model/config.rs` reads and rewrites its text, `platform` finds and
reads the file, `app/settings.rs` joins them. Within one crate the build can't enforce this, so
`tests/layers.rs` fails when a layer's source names a layer it must not use.

**Why.** Four layouts were compared: ports and adapters across four crates, one crate per domain in layer folders, a
core library plus a binary crate, and a single crate. A single crate is what the official guides describe for a
program of this size:

- The Rust Book, ch. 12: "Split your program into a main.rs file and a lib.rs file and move your program's logic to
  lib.rs", because "you can't test the main function directly".
- The Rust CLI Book: logic in the library, and black-box tests that run the binary from `tests/cli.rs` with
  `assert_cmd`.

**Deviation.** The standard project skeleton asks for layers enforced by the build (separate packages) from the
first line. Here they are modules checked by a test instead. Split into crates under `crates/<layer>/<crate>` when a
second binary, a second front end or a published library appears.

## 2. Flags kept from metadatos

The flags are those of [metadatos](https://github.com/Ran-n/metadatos), not of the 2019 `metadata` script, so existing
habits and scripts keep working: `-v` view, `-m` update Revised, `-c` create, `-d` delete, and `-h`, `?`, `-?` or
`--help` for help. In the 2019 script, `-m` only showed the header. `-V` or `--version` prints `metadata X.Y.Z`, the
line every release answers with.

## 3. Exit codes and messages

`0` success, `1` the command failed, `2` the command line couldn't be understood (an unknown flag, a missing file or
an extra argument), which is the usual convention for usage errors.

| Case | Exit | Output |
| --- | --- | --- |
| `-v`, header found | 0 | the field lines on stdout |
| `-v`, no header | 0 | nothing (scripts test for empty output, then run `-c`) |
| `-c` on a file that already has a header | 0 | `note:` on stderr, file untouched |
| `-d` on a file without a header | 0 | `note:` on stderr, file untouched |
| `-c` with no author and no terminal to ask (see section 7) | 1 | `error:` on stderr, file untouched |
| `--set-author`, `--author` | 0 | the author and the settings file's path on stdout |
| `--config` | 0 | the settings file's path, every setting and any ignored line on stdout |
| `--config edit`, saved | 0 | the new settings on stdout, as `--config` prints them |
| `--config edit`, closed without changes | 0 | `note:` on stderr, nothing written |
| `--config edit`: the editor fails, or a mistake isn't fixed | 1 | `error:` on stderr, the settings untouched |
| `--config edit` on the screen, with no terminal | 1 | `error:` pointing to `--config edit text` |
| a broken or unreadable settings file | 1 | `error:` naming the file (and the bad line) |
| `-m` with no author set and no terminal to ask | 0 | Revised updated; `note:` that Authors was left as it was |
| any flag on a `.json` file (no comments to hold a header) | 1 | `error:` on stderr, file untouched |
| `-m` on a file without a Revised line | 1 | `error:` on stderr: the one command whose job can't be done |
| file missing, a folder, not UTF-8, read-only | 1 | `error:` on stderr, file untouched |

`-c` never creates a missing file, as in metadatos. A file is written only when the command changed it.

## 4. The header format, and metadatos' format

Headers for the types that only have line comments are byte for byte what metadatos wrote:
`tests/golden/create.{toml,py}` were produced by the Python original with its clock fixed, and `tests/golden.rs`
checks the rewrite against them. Rust and Markdown headers are block comments now (section 11);
`tests/golden/metadatos.{rs,md}`, also written by the original, check that its headers are still read and deleted,
and that `-m` turns each into `create.rs` and `create.md`. Files stamped by metadatos therefore keep working with
`-v`, `-m` and `-d`.

- **Block comment** (where the language has one): the opener on its own line, the lines `+ Authors: 	…`,
  `Created`, `Revised`, the closer on its own line, and a blank line. Nothing is indented: rustfmt strips the
  indentation of a block comment that starts in the first column, so an indented header would change on every
  `cargo fmt` and back on every `-m`. A header is found only as an opener, field lines and a closer together, so a
  stray `+ Revised:` line elsewhere is never taken for one.
- **Line comments** (`.sh`, `.bash`, any other extension, and the line-only types of section 11): a separator
  `<open> ` + dashes to 80 columns + `<close>`, the lines `<open>+ Authors: 	…`, `Created`, `Revised`, a second
  separator and a blank line. metadatos also wrote Rust (`//`) and Markdown (`[//]: # (`, closer ` )`) this way.
- **Python** (`.py`, `.pyw`): `Authors: …`, `Created: …`, `Revised: …` inside the module docstring.
- **Time:** local time, `YYYY/MM/DD HH:MM:SS.ffffff`.
- **Reading** is more lenient than writing: separators of any width, and older field lines with extra spaces
  (`+  Revised:`) are recognised.

## 5. Changes from metadatos

Each fixes a bug that metadatos had (its TODO item 3 and the caveats in the global file-headers rule):

- **A file's own shebang stays on line 1.** The type's default (`#!/bin/sh`, `#!/bin/bash`,
  `#!/usr/bin/env python3`) is added only to a file without one; metadatos put `#! /bin/sh` above an existing
  `#!/usr/bin/env bash`, so the script ran under `sh`. `#![` is a Rust inner attribute, not a shebang. The `.sh`
  default is now `#!/bin/sh` (no space).
- **Line breaks, BOM and final newline are kept.** Each line keeps its own break; new lines take the file's first
  break (LF when it has none). metadatos wrote CRLF on Windows and always added a final newline.
- **A Python module docstring gets the fields instead of a second docstring** placed above it (which made ruff
  report E402). The fields go at its top, followed by a blank line; a one-line docstring is opened up. A docstring
  with a prefix (`r"""`) is left alone and a fields-only docstring is added above it, as before.
- **`-c` is idempotent:** it leaves a file that already has a header (metadatos stacked a second one).
- **`-d` removes the whole header**, separators and blank line included (metadatos left the separators), so `-c`
  then `-d` gives back the original bytes whenever the file had its own shebang or its type has no default one.
- **Errors are messages, not tracebacks,** and nothing is written on failure.

## 6. Kept as they were

- metadatos' types and the `#` fallback for every other extension. Extensions now match in any case (`.PY`). The
  types added since are in section 11.

## 7. The author comes from a settings file the program writes itself

metadatos wrote one fixed author into every header. Here the author is, in order:

1. `METADATA_AUTHOR`, written as given: a one-off override (a CI job, a shared machine);
2. with `metadata --repo-git-identity on` (`repo_git_identity = true` in the settings), the `user.name` and
   `user.email` of the repository the file is in, as set in that repository's own `.git/config` (for a repository
   where you sign as someone else, such as a work identity);
3. the `author` line of the settings file, written by `metadata --set-author "Name <email>"`;
4. otherwise, on the first `-c` run in a terminal, the user is asked once; the answer is saved in the settings file
   and used from then on;
5. with no terminal to ask (a hook, a pipe, a script), or a blank answer, `-c` fails with exit code 1 and says to run
   `--set-author`. Nothing is guessed, and nothing ever waits for an answer that can't come.

A built-in default was dropped on purpose: metadatos and the 2019 script expected each user to edit the author in the
source, which a downloaded binary can't do, and a default name would end up in other people's files.

**Where the settings file is:** `%APPDATA%\metadata\config.toml` on Windows, `$XDG_CONFIG_HOME/metadata/config.toml`
or `~/.config/metadata/config.toml` on Linux and macOS, or the path in `METADATA_CONFIG`. It is the same file for
every copy of the program, so moving or replacing `metadata.exe` loses nothing.

**Why a file the program writes:** the program stays one self-contained executable, with nothing to install or
place beside it; the first `--set-author` creates the file and its folder. Git's identity was tried and dropped:
the author shouldn't depend on another tool, and starting git cost about 20 ms per `-c`.

**Format:** a small TOML subset, `author = "Name <email>"` with `\"` and `\\` escapes and `#` comments, read without
a TOML library. `--set-author` rewrites only that line, so later keys and the user's comments survive. A malformed
`author` line is an error naming its line number, never ignored.

**Cost:** reading it adds no measurable time: `-c` took 6.9 ms with the author from `METADATA_AUTHOR` and 6.9 ms
from the file (median of 60 runs on Windows; metadatos took 46 ms).

**The repository's identity is read, not asked of git.** The program walks up from the file to the nearest
`.git` (a folder, or a worktree's or submodule's `gitdir:` file, whose `commondir` leads to the main repository) and
parses its `config` for `[user]`: no git process, so it costs microseconds instead of the ~20 ms of starting git,
and works where git isn't installed. Only the repository's own config counts, never the global `~/.gitconfig`:
the saved author already plays that part. `[include]` and `[includeIf]` files are not followed.

**Seeing and editing all of it:** `--config` prints the path and every setting, defaults included, and lists the lines
that set nothing (an unknown key, a key set twice, a line that isn't `key = value`), so a typo shows instead of being
silently skipped. Those lines are ignored rather than refused, so settings written by a newer version still work.
`--config edit text` (or `config_editor = "text"`, section 10) opens a copy, `config.edit.toml` beside the file, in
`$VISUAL`, else `$EDITOR`, else Notepad on Windows and `vi` elsewhere; the command line runs through the shell, so it
may carry arguments (`code --wait`). When
the editor closes, the copy replaces the settings (atomically, section 8) only if it reads correctly. A mistake is
shown with an offer to reopen the copy, mistake included; declining, or nobody to answer, leaves the settings as they
were, so a typo never breaks the next `-c`. A copy already there means another edit is open, and is refused rather
than overwritten. Without a settings file, the copy starts with every key commented out and explained.

**When it is read:** only when a header is really added, or for `--author`. `-v`, `-m`, `-d`, and `-c` on a file that
already has a header never touch it, and `-c` never creates it.

## 8. Every write is atomic

A file is never rewritten in place: the new content goes to a hidden temporary file in the same folder
(`.name.<pid>.metadata-tmp`), which is then renamed over the original. A rename within one folder is atomic on
Windows and on Unix, so a crash, a killed process or a full disk leaves the old file or the new one, never a mix, and
a failed write removes the temporary file. This holds for source files and for the settings file.

- **Permissions** are copied to the temporary file first, so a script stays executable.
- **Symbolic links** are followed: the file they point to is replaced and the link stays a link.
- **Read-only files** are refused with an error instead of being replaced (a rename would otherwise get around the
  read-only flag on Unix).
- **Not flushed to disk** before the rename: flushing costs milliseconds per run on Windows, and the risk it covers
  (a power cut in that instant) is the one every editor that doesn't flush also takes.
- **Hard links** to the file are not updated (the rename makes a new file), as with most editors.

## 9. Whoever edits a file joins its Authors

`-m` updates Revised and adds the current author (found as in section 7) to the Authors line when they aren't on it
yet: `Authors: Ran# <r@example.com>, Lago <l@example.com>`. `-c` on a file that already has a header changes
nothing, Authors included.

- **Same person:** two entries match when their e-mails do (ignoring case), so a changed display name doesn't add a
  second entry; entries without an e-mail match on their whole text. Entries are separated by commas, so a name
  shouldn't contain one.
- **No author set:** in a terminal, `-m` asks once, like `-c`; with nobody to ask (a hook), it still updates Revised
  and says Authors was left as it was, because a hook that runs `-m` after every edit must never fail for this.
- **A broken settings file** fails `-m` like `-c`, and the file is left untouched.

## 10. A settings screen in the terminal

`metadata --config edit` opens a screen in the terminal that lists every setting and edits it in place: the arrows
(or j and k) move, Enter types a value on its row or flips a switch, `s` or Ctrl+S saves, `q` or Escape quits
and asks first when something isn't saved. `config_editor = "text"` makes it open the text editor instead (section
7), and `--config edit tui` or `--config edit text` chooses for one run.

- **The author is two rows**, its name and its e-mail, though the file keeps one `author = "Name <email>"`: typing
  each part alone can't break the `<…>` around the address, so `<` and `>` are refused in both. An empty e-mail
  leaves the name alone, as a git identity without one does; the e-mail waits until there is a name.
- **Settings only.** Viewing and changing headers stays on the command line, where scripts and hooks use it.
- **The screen is the default** because it needs nothing installed and can't produce a file that doesn't read.
- **Settings that don't read** open in the text editor, the one place they can be fixed; asking for the screen on
  them is an error naming the bad line.
- **Saving** rewrites only the lines that changed (comments and unknown lines stay) and replaces the file atomically
  (section 8). A file changed by something else while the screen is open is not overwritten: that save is refused
  on the screen, and the changes stay there.
- **No colours:** only bold, dim and reversed text, which read the same on light and dark terminal themes; a test
  checks that no cell sets a colour. Unavailable keys (save with nothing to save) are dimmed.
- **ratatui with crossterm** draw it: the most used Rust terminal UI library, supporting Windows, Linux and macOS
  terminals; without its default features it adds about 30 crates and keeps the program one executable.
- **MVVM:** `cli/form.rs` holds the state and the key rules with no terminal; `cli/tui.rs` only draws a form and
  turns terminal events into keys (only presses: Windows also reports releases). The form is tested on its own, the
  drawing on ratatui's test backend cell by cell, and the whole binary in a real pseudo-terminal (ConPTY on Windows)
  with real key presses.

## 11. More file types, in block comments where they exist

Each type is one row of `filetype::KNOWN`: its extensions, its comment style, an optional default shebang and an
optional first line to keep on top. `-v`, `-m` and `-d` work the same on every style.

- **A block comment where the language has one,** since one comment reads as one header and can be folded in an
  editor: `/* */` (Rust, the C family, JavaScript, TypeScript, Go, Swift, Kotlin, PHP, CSS, SCSS, Less, JSONC, SQL),
  `<!-- -->` (Markdown, HTML, XML and the formats built on it), `<# #>` (PowerShell), `--[[ ]]` (Lua), `{- -}`
  (Haskell, Elm), `#= =#` (Julia), `#[ ]#` (Nim), `#| |#` (Lisp, Scheme, Racket).
- **Line comments where there is no block comment:** `;` (INI, assembly, Clojure, Emacs Lisp), `%` (TeX, Erlang),
  `::` (batch), `"` (Vim), `'` (Visual Basic), and `#` for the scripting and configuration languages. Ruby's
  `=begin`/`=end` and Perl's POD are left aside: they are documentation markers, not plain comments.
- **Rust and Markdown changed shape** (asked for: block comments are preferred). Markdown's `<!-- -->` is hidden
  when rendered, as `[//]: #` was.
- **Older headers are upgraded, not kept** (asked for: there is no reason to keep the old style once a new one
  exists). Each type names the shape metadatos wrote for it when that differs from its own: `//` for Rust,
  `[//]: #` for Markdown, and `#` for every type added here, which metadatos covered with its `#` fallback.
  `-v` and `-d` read such a header as it is, and `-c` leaves it (the file already has a header); the first `-m`
  rewrites it in the current shape with its Authors and Created (its Revised when it had no Created), below a first
  line that must stay first, then updates Revised and Authors (`header/legacy.rs`). An older header without a
  Revised line still fails `-m`, as any header without one does.
- **A first line kept on top:** `<?xml` (a comment before the XML declaration makes the document invalid),
  `<?php` (a comment above it would be printed as page text), `@charset` (it must be the first thing in a
  stylesheet) and `@echo off` (so nothing above it is echoed), matched in any case. Without it, the header goes on
  line 1 as usual; a PHP file that starts with HTML therefore shows the header as text, as the `#` fallback did.
- **No dashes inside `<!-- -->`:** XML forbids `--` in a comment, so the block has no separator lines.
- **Batch comments are `::`,** not `REM`: while echo is still on, `REM` lines are printed and `::` lines are not.
- **No default shebang** for any new type: a library file never needs one, and a script's own is kept.
- **`.pyi` stubs** get the docstring format without Python's shebang, since stubs are never run.
- **JSON is refused** by every flag with exit code 1: it has no comments, so any header would break the file, which
  the `#` fallback did before. `.jsonc` and `.json5` allow comments and get `//`.
- **Ambiguous extensions are left out:** `.m` (Objective-C or MATLAB) and `.cls` (TeX or Visual Basic) keep the
  `#` fallback rather than a guess.
