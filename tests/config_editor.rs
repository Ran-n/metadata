// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:23:10.656303
//+ Revised: 	2026/11/28 21:50:11.431920
// -----------------------------------------------------------------------------

//! `--config edit` with a real editor run through the shell, and the command line `--config` accepts.

use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::TempDir;

/// An editor command line that appends `author = "Vera"` to the file it is given.
const APPENDS_VERA: &str = if cfg!(windows) { "echo author = \"Vera\">>" } else { "printf 'author = \"Vera\"\\n' >>" };
/// An editor command line that ends with a failure.
const FAILS: &str = if cfg!(windows) { "exit 3" } else { "false" };

/// `metadata` with its settings in a folder whose name has a space, and `VISUAL` set to `editor`.
fn metadata(dir: &TempDir, editor: &str) -> Command {
    let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
    let settings = dir.path().join("my settings").join("config.toml");
    command.env_remove("METADATA_AUTHOR").env("METADATA_CONFIG", settings).env("VISUAL", editor);
    command
}

#[test]
fn a_real_editor_gets_the_path_even_with_a_space_in_it() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    metadata(&dir, APPENDS_VERA)
        .args(["--config", "edit", "text"])
        .assert()
        .success()
        .stdout(contains("author             Vera"));
    let saved = fs::read_to_string(dir.path().join("my settings").join("config.toml")).expect("saved");
    assert!(saved.trim_end().ends_with("author = \"Vera\""), "{saved}");
    metadata(&dir, "").arg("--config").assert().success().stdout(contains("Vera").and(contains("not created").not()));
}

#[test]
fn a_real_editor_that_fails_is_reported() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let assert = metadata(&dir, FAILS).args(["--config", "edit", "text"]).assert().code(1);
    assert.stderr(contains(format!("the editor `{FAILS}` failed: it ended with")));
    assert!(!dir.path().join("my settings").join("config.toml").exists());
}

#[test]
fn config_takes_only_edit_and_then_tui_or_text() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let bad = metadata(&dir, "").args(["--config", "show"]).assert().code(2);
    bad.stderr(contains("'--config' takes nothing or edit, not 'show'"));
    let not_an_editor = metadata(&dir, "").args(["--config", "edit", "vim"]).assert().code(2);
    not_an_editor.stderr(contains("'--config edit' takes tui or text, not 'vim'"));
    let extra = metadata(&dir, "").args(["--config", "edit", "text", "x"]).assert().code(2);
    extra.stderr(contains("unexpected argument 'x'"));
}
