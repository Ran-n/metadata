// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/27 10:22:23.409348
//+ Revised: 	2026/11/29 14:07:02.426514
// -----------------------------------------------------------------------------

//! Where a new header's author comes from: `METADATA_AUTHOR`, else the settings file, else an error.
//!
//! The binary tests point `METADATA_CONFIG` at a temporary file, so they never read or write the real settings.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use metadata::model::author::{Origin, Sources, joined, resolve, split};
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::TempDir;

// ---- name and e-mail ----

#[test]
fn an_author_splits_into_its_name_and_email() {
    assert_eq!(split(" Alba Ruiz <a@example.com> "), ("Alba Ruiz", Some("a@example.com")));
    assert_eq!(split("Alba"), ("Alba", None));
    assert_eq!(split("Alba <>"), ("Alba", None), "an empty e-mail is none");
    assert_eq!(split("Alba <a@example.com> x"), ("Alba <a@example.com> x", None), "not Name <email>: all name");
}

#[test]
fn a_name_and_email_join_into_an_author() {
    assert_eq!(joined(" Alba ", " a@example.com "), "Alba <a@example.com>");
    assert_eq!(joined("Alba", "  "), "Alba");
}

// ---- which source wins ----

fn sources(variable: Option<&str>, settings: Option<&str>) -> Sources {
    Sources { variable: variable.map(str::to_owned), repository: None, settings: settings.map(str::to_owned) }
}

#[test]
fn the_variable_wins_over_the_settings() {
    assert_eq!(resolve(&sources(Some("Alba"), Some("Lago"))), Some(("Alba".into(), Origin::Variable)));
}

#[test]
fn the_settings_are_used_without_the_variable() {
    assert_eq!(resolve(&sources(None, Some(" Lago "))), Some(("Lago".into(), Origin::Settings)));
    assert_eq!(resolve(&sources(Some("  "), Some("Lago"))), Some(("Lago".into(), Origin::Settings)));
}

#[test]
fn nothing_or_blanks_name_nobody() {
    assert_eq!(resolve(&Sources::default()), None);
    assert_eq!(resolve(&sources(Some(""), Some(" "))), None);
}

// ---- the binary ----

/// A temporary folder holding the settings file (`settings/config.toml`, not created yet) and test files.
struct Place {
    dir: TempDir,
}

impl Place {
    fn new() -> Self {
        Self { dir: tempfile::tempdir().expect("a temporary folder") }
    }

    fn settings(&self) -> PathBuf {
        self.dir.path().join("settings").join("config.toml")
    }

    fn metadata(&self) -> Command {
        let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
        command.env_remove("METADATA_AUTHOR").env("METADATA_CONFIG", self.settings());
        command
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, "echo hi\n").expect("the test file is written");
        path
    }

    fn write_settings(&self, content: &[u8]) {
        fs::create_dir_all(self.settings().parent().expect("a folder")).expect("folder made");
        fs::write(self.settings(), content).expect("written");
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

#[test]
fn set_author_saves_it_and_create_uses_it() {
    let place = Place::new();
    let saved = contains("new headers will name Alba <alba@example.com>").and(contains("config.toml"));
    place.metadata().args(["--set-author", "Alba <alba@example.com>"]).assert().success().stdout(saved);
    assert!(read(&place.settings()).contains("author = \"Alba <alba@example.com>\"\n"));
    let path = place.file("a.sh");
    place.metadata().arg("-c").arg(&path).assert().success();
    assert!(read(&path).contains("#+ Authors: \tAlba <alba@example.com>\n"));
}

#[test]
fn set_author_again_replaces_it_and_keeps_other_lines() {
    let place = Place::new();
    place.write_settings(b"# mine\nauthor = \"Old\"\nother = 1\n");
    place.metadata().args(["--set-author", "New"]).assert().success();
    assert_eq!(read(&place.settings()), "# mine\nauthor = \"New\"\nother = 1\n");
}

#[test]
fn the_variable_overrides_the_settings_file() {
    let place = Place::new();
    place.metadata().args(["--set-author", "Alba"]).assert().success();
    let path = place.file("a.rs");
    place.metadata().env("METADATA_AUTHOR", "Lago").arg("-c").arg(&path).assert().success();
    assert!(read(&path).contains("\n+ Authors: \tLago\n"));
}

#[test]
fn author_shows_the_author_and_its_source() {
    let place = Place::new();
    place.metadata().arg("--author").assert().code(1).stderr(contains("run metadata --set-author"));
    place.metadata().args(["--set-author", "Alba"]).assert().success();
    let shown = contains("Alba  (from").and(contains("config.toml"));
    place.metadata().arg("--author").assert().success().stdout(shown);
    let variable = place.metadata().env("METADATA_AUTHOR", "Lago").arg("--author").assert();
    variable.success().stdout("Lago  (from METADATA_AUTHOR)\n");
}

#[test]
fn with_no_author_anywhere_create_fails_and_leaves_the_file() {
    let place = Place::new();
    let path = place.file("a.sh");
    place.metadata().arg("-c").arg(&path).assert().code(1).stderr(contains("no author for new headers"));
    assert_eq!(read(&path), "echo hi\n");
    assert!(!place.settings().exists(), "-c must not create the settings file");
}

#[test]
fn a_blank_author_is_refused() {
    let place = Place::new();
    place.metadata().args(["--set-author", "  "]).assert().code(1).stderr(contains("the author can't be blank"));
    assert!(!place.settings().exists());
}

#[test]
fn set_author_without_a_value_is_a_usage_error() {
    Place::new().metadata().arg("--set-author").assert().code(2).stderr(contains("'--set-author' needs the author"));
    Place::new()
        .metadata()
        .args(["--author", "a.sh", "x"])
        .assert()
        .code(2)
        .stderr(contains("unexpected argument 'x'"));
}

#[test]
fn a_broken_settings_file_is_reported() {
    let place = Place::new();
    let path = place.file("a.sh");
    place.write_settings(b"author = Alba\n");
    let bad_line = contains("line 1 should read author = \"Name <email>\"");
    place.metadata().arg("-c").arg(&path).assert().code(1).stderr(bad_line);
    place.write_settings(b"author = \"\xff\"\n");
    place.metadata().arg("-c").arg(&path).assert().code(1).stderr(contains("is not UTF-8 text"));
    assert_eq!(read(&path), "echo hi\n");
}

#[test]
fn an_unreadable_settings_path_is_reported() {
    let place = Place::new();
    fs::create_dir_all(place.settings()).expect("a folder where the file should be");
    place.metadata().arg("--author").assert().code(1).stderr(contains("cannot read"));
    place.metadata().args(["--set-author", "A"]).assert().code(1).stderr(contains("cannot read"));
}

#[test]
fn a_settings_folder_that_cannot_be_made_is_reported() {
    let place = Place::new();
    let blocker = place.file("blocker");
    let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
    command.env_remove("METADATA_AUTHOR").env("METADATA_CONFIG", blocker.join("config.toml"));
    command.args(["--set-author", "A"]).assert().code(1).stderr(contains("cannot"));
}

#[test]
fn without_any_settings_folder_the_error_says_how_to_choose_one() {
    let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
    command.env_remove("METADATA_AUTHOR").env_remove("METADATA_CONFIG").env_remove("APPDATA");
    command.env_remove("XDG_CONFIG_HOME").env_remove("HOME");
    command.arg("--author").assert().code(1).stderr(contains("set METADATA_CONFIG to its path"));
}

#[test]
fn a_file_that_already_has_a_header_needs_no_author() {
    let place = Place::new();
    let path = place.dir.path().join("a.sh");
    fs::write(&path, "#+ Authors: \tA\n").expect("written");
    place.metadata().arg("-c").arg(&path).assert().success().stderr(contains("already has a header"));
}
