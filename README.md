<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 06:02:28.504583
+ Revised: 	2026/12/24 19:29:52.513075
-->

<div align="center">

# metadata

### Who wrote this file, and when

A small command-line tool that writes, shows, updates and removes the author and date lines at the top of your source
files. One command, no setup, the same result on every computer.

[![License: PBL v2.0](https://img.shields.io/badge/license-PBL%20v2.0-blue?style=flat-square)](LICENSE)
[![Status: in development](https://img.shields.io/badge/status-in%20development-orange?style=flat-square)](#questions)

<a href="#why-metadata">Why</a> · <a href="#a-session-with-metadata">Walk-through</a> ·
<a href="#download-and-install">Download</a> · <a href="#questions">Questions</a> ·
<a href="#run-from-source">Source</a> · <a href="#license">License</a>

</div>

> [!NOTE]
> A rewrite of [metadatos](https://github.com/Ran-n/metadatos) in Rust. All four commands work and write the same
> headers metadatos wrote. [Download it](#download-and-install) or [run it from source](#run-from-source); see the
> [changelog](CHANGELOG.md) for what changed.

---

## Why metadata?

Knowing when a file was created and last changed, and by whom, is useful long after git history has been squashed,
copied or lost. Keeping those lines right by hand is tedious and they drift.

- **One command per job.** View, create, update or delete a header with a single flag.
- **Works on any computer.** One self-contained program, nothing else to install.
- **Leaves your file alone.** Only the header changes: line endings, BOM, shebang and content stay as they were.
- **Knows the file type.** Each language gets its own comment style.
- **Never half-written.** Every change replaces the whole file at once, so a crash can't leave it broken.
- **Safe to repeat.** Creating a header twice gives one header; deleting it gives back the file you started with.

---

## A session with metadata

1. You start a new script, `backup.sh`, and run `metadata -c backup.sh`. It gains a header with your name and today's
   date and time. The first time, it asks who you are and remembers it; change it with
   `metadata --set-author "Name <email>"`. With `metadata --repo-git-identity on`, a repository that sets its own
   git `user.name` and `user.email` gets those instead. `metadata --config` lists every setting, and
   `metadata --config edit` opens a screen in the terminal to change them (or your text editor, if you prefer).
2. A week later you fix a bug in it and run `metadata -m backup.sh`. The **Revised** line changes, and if a colleague
   runs it, they are added to **Authors** (once).
3. Someone asks when the script was written: `metadata -v backup.sh` prints the header.
4. Before publishing a copy without it, `metadata -d backup.sh` removes the header and nothing else.

`backup.sh` after step 1, keeping its own shebang on line 1:

```sh
#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/26 08:21:17.353267
#+ Revised: 	2026/11/26 08:21:17.353267
# ------------------------------------------------------------------------------

tar czf backup.tgz ~/notes
```

A language with block comments gets the header in one block; a language with only line comments gets a block of
line comments.

| File type | Header style | Shebang added when the file has none |
| --- | --- | --- |
| `.py`, `.pyw` | `Authors:` lines at the top of the module docstring | `#!/usr/bin/env python3` |
| `.pyi` | the same, in the stub's docstring | — |
| `.sh` | `#+` comment block | `#!/bin/sh` |
| `.bash` | `#+` comment block | `#!/bin/bash` |
| `.rs`, C, C++, C#, Java, Kotlin, Scala, Go, Swift, Dart, JavaScript, TypeScript, Zig, Protobuf, SCSS, Less, JSONC, SQL | one `/* … */` block | — |
| `.php`, `.css` | one `/* … */` block, below `<?php` or `@charset` | — |
| `.md`, HTML, XML, SVG, XAML, project files, Vue, Svelte | one `<!-- … -->` block (hidden when Markdown is rendered), below `<?xml` | — |
| PowerShell, Lua, Haskell, Elm, Julia, Nim, Lisp, Scheme, Racket | one block: `<# #>`, `--[[ ]]`, `{- -}`, `#= =#`, `#[ ]#`, `#\| \|#` | — |
| `.ini`, `.iss` (Inno Setup), `.asm`, Clojure, Emacs Lisp | `;+` comment lines | — |
| `.tex`, `.sty`, Erlang | `%+` comment lines | — |
| `.bat`, `.cmd` | `::+` comment lines (not echoed), below `@echo off` | — |
| `.vim` | `"+` comment lines | — |
| `.vb`, `.vbs`, `.bas` | `'+` comment lines | — |
| `.json` | refused: JSON has no comments | — |
| any other (Ruby, Perl, R, YAML, TOML, …) | `#+` comment lines | — |

A header written the older way, as metadatos did (`//+` lines in Rust, `[//]: # (+ … )` in Markdown, and `#+` lines in
every type it didn't know, such as `.js` or `.html`), is still found by `-v` and `-d`, and the first `-m` rewrites it
in the current style, keeping its Authors and Created.

`metadata -h` lists every extension.

---

## Download and install

Download the program for your system from the [latest release](https://github.com/Ran-n/metadata/releases/latest)
(also on [GitLab](https://gitlab.com/Ran-n/metadata/-/releases)).
Each system has a setup and a portable program:

| System | Setup | Portable |
|--------|-------|----------|
| Windows, x86-64 | `metadata-<version>-windows-x86_64-setup.exe` | `metadata-<version>-windows-x86_64-portable.exe` |
| Windows, ARM64 | `metadata-<version>-windows-aarch64-setup.exe` | `metadata-<version>-windows-aarch64-portable.exe` |
| Linux, x86-64 | `metadata-<version>-linux-x86_64-setup.sh` | `metadata-<version>-linux-x86_64-portable` |
| Linux, ARM64 | `metadata-<version>-linux-aarch64-setup.sh` | `metadata-<version>-linux-aarch64-portable` |
| macOS, Intel | `metadata-<version>-macos-x86_64-setup.sh` | `metadata-<version>-macos-x86_64-portable` |
| macOS, Apple silicon | `metadata-<version>-macos-aarch64-setup.sh` | `metadata-<version>-macos-aarch64-portable` |

- **Setup:** on Windows, run it; it installs for everyone on the computer, so Windows asks for administrator permission
  (you can choose to install it only for you, which needs none), puts metadata on `PATH` and adds a Start menu entry that
  opens its settings. On Linux and macOS, run `sh metadata-<version>-<system>-setup.sh`: it
  installs `~/.local/bin/metadata` without sudo and puts that folder on your `PATH`;
  `sh ~/.local/share/metadata/uninstall.sh` removes it, even once the setup file is gone. Uninstalling keeps your
  settings.
- **Portable:** one self-contained file; put it in a folder on your `PATH`, renamed to `metadata` (`metadata.exe` on
  Windows). On Linux and macOS, `chmod +x` it first. The Linux programs are static, so they run on any distribution.

Both update themselves the same way (below). The 0.1.0 release had portable programs for Windows x86-64 and Linux
only.

### Check a download

Each file has a BLAKE3 checksum (`.b3`) and a signature (`.minisig`) beside it. Check the checksum with
`b3sum --check <file>.b3`, and the signature with [minisign](https://jedisct1.github.io/minisign/) and either of
metadata's release keys:

```sh
minisign -Vm <file> -P RWRKrCRL/fxNMdjg6BysDaf1kETuguKXbyGeISR5PhemsSLXxCP3CThy
minisign -Vm <file> -P RWSb07wwO5dHDjhDynaqHaTkwgKSdS3yba8cXH27ylk/RdbV1v9WZ2g3
```

The first key signs every release; the second is a backup kept apart from it. The 0.1.0 files were published before
the keys existed and have checksums only.

### Updates

`metadata --update` installs a newer release, after asking (`--update --yes` doesn't ask); `metadata --update check`
only says whether one is out. Run in a terminal, metadata also looks once a day and prints one line when a new release
is out; `metadata --update skip` silences that line until a newer one, and `check_automatically = false` in the
settings (`metadata --config edit`) turns the daily look off. A download is installed only when its signature and
checksum hold. When metadata is installed for all users on Windows, updating asks for administrator permission. A copy
built from source never updates itself.

**Privacy:** the daily look asks GitHub and GitLab for the latest release, sending only the address and
`User-Agent: metadata/<version>`: nothing about you, your files or your computer. It never runs in hooks, pipes or
scripts.

---

## Questions

<details><summary><b>Is it free?</b></summary>

Yes, for personal and non-commercial use. Commercial use shares revenue with its contributors, as the
[PayBack License (PBL) v2.0](LICENSE) explains.

</details>

<details><summary><b>Does it replace metadatos?</b></summary>

Yes. It takes the same flags and writes the same headers, so files stamped by
[metadatos](https://github.com/Ran-n/metadatos) keep working. It also fixes metadatos' bugs: a script's own shebang
stays on line 1, files keep their line endings, and a Python docstring isn't doubled.
[Design decisions](docs/design-decisions.md#5-changes-from-metadatos) lists every difference.

</details>

<details><summary><b>What does the name mean?</b></summary>

It writes a file's metadata. It is also the name of the [original 2019 script](https://github.com/Ran-n/scripts) this
tool grew from.

</details>

<details><summary><b>How do I report a problem?</b></summary>

Follow [Reporting Bugs](CONTRIBUTING.md#reporting-bugs) and open an issue on
[GitHub](https://github.com/Ran-n/metadata/issues).

</details>

---

## Run from source

You need [Rust](https://www.rust-lang.org/tools/install); the repository pins the version it uses. Then:

```sh
git clone https://github.com/Ran-n/metadata.git
cd metadata
cargo run -- -h
```

**Test it:** `cargo test` (coverage: `cargo llvm-cov --fail-under-lines 99`)

**Build it:** `cargo build --release` (the program is `target/release/metadata`)

---

## Contributing

Contributions are welcome; [CONTRIBUTING.md](CONTRIBUTING.md) explains how. Contributors are recorded in
[CONTRIBUTORS](CONTRIBUTORS), which is also the license's revenue-share record.

---

## Technical details

| Document | What's in it |
| --- | --- |
| [Design decisions](docs/design-decisions.md) | How the code is laid out and why, flags, exit codes, the updater |
| [Releases](docs/releases.md) | Building, signing and publishing a release; the release keys |
| [Third-party licenses](docs/third-party-licenses.md) | Every crate metadata is built from, with its license |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to report bugs, suggest features and submit changes |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each version |
| [CONTRIBUTORS](CONTRIBUTORS) | Who owns the project and shares its revenue |

**Built with** Rust.

---

## License

[PayBack License (PBL) v2.0](LICENSE): free for personal and non-commercial use; commercial use shares revenue with the
contributors. `metadata --about` (also at the bottom of the settings screen) names the build, the author, the
license and these links. metadata is built from open-source crates, each under its own license: see
[Third-party licenses](docs/third-party-licenses.md).

---

<div align="center">

<a href="https://breren.com"><img src="assets/branding/breren-logo.svg" width="56" alt="Breren logo"></a>

Made by **[Breren](https://breren.com)**

</div>
