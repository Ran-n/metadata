// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:50:11.160977
//+ Revised: 	2026/11/29 00:04:34.825073
// -----------------------------------------------------------------------------

//! `--config edit` on the settings screen, in-process: which editor opens, saving only the lines that changed, and
//! never overwriting a file that changed meanwhile. The screen is the real loop on a test backend fed scripted keys.

#[path = "support/config_run.rs"]
#[expect(dead_code, reason = "the support is shared by the --config tests, and each uses only part of it")]
mod support;

use std::process::ExitCode;

use assert_cmd::Command;
use metadata::cli::form::Key;
use metadata::model::config::{self, ConfigEditor};
use predicates::str::contains;
use support::{Place, Press, Script, Step};

fn keys(keys: &[Key]) -> Vec<Press> {
    keys.iter().map(|&key| Press::Key(key)).collect()
}

// ---- which editor opens ----

#[test]
fn without_settings_the_screen_opens_and_says_the_file_is_new() {
    let place = Place::new();
    let ran = place.edit_on_screen(keys(&[Key::Char('q')]));
    assert!(ran.screen.opened && ran.editor.commands.is_empty());
    assert!(ran.screen.last_frame.contains("The file doesn't exist yet; saving creates it."));
    assert_eq!(ran.code, ExitCode::SUCCESS);
    assert!(ran.err.starts_with("note: nothing was changed in "), "{}", ran.err);
    assert!(place.read_settings().is_none(), "quitting writes nothing");
}

#[test]
fn config_editor_text_opens_the_text_editor_and_tui_or_text_on_the_line_wins() {
    let place = Place::new();
    place.write_settings("config_editor = \"text\"\n");
    let ran = place.run(&["--config", "edit"], &[], Script { steps: vec![Step::Close], ..Script::default() });
    assert!(!ran.screen.opened && ran.editor.commands.len() == 1);
    let ran =
        place.run(&["--config", "edit", "tui"], &[], Script { presses: keys(&[Key::Escape]), ..Script::default() });
    assert!(ran.screen.opened && ran.editor.commands.is_empty());
}

#[test]
fn broken_settings_open_in_the_text_editor_where_they_can_be_fixed() {
    let place = Place::new();
    place.write_settings("author = Alba\n");
    let script = Script { steps: vec![Step::Save("author = \"Alba\"\n")], ..Script::default() };
    let ran = place.run(&["--config", "edit"], &[], script);
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    assert!(!ran.screen.opened);
    assert_eq!(place.read_settings().as_deref(), Some("author = \"Alba\"\n"));
}

#[test]
fn broken_settings_refuse_the_screen_when_it_is_asked_for() {
    let place = Place::new();
    place.write_settings("author = Alba\n");
    let ran = place.run(&["--config", "edit", "tui"], &[], Script::default());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("line 1 should read author") && !ran.screen.opened, "{}", ran.err);
}

// ---- saving ----

#[test]
fn saving_rewrites_only_the_changed_lines_and_keeps_comments() {
    let place = Place::new();
    place.write_settings("# mine\nauthor = \"Alba\" # me\n");
    let mut presses = keys(&[Key::Down, Key::Enter]);
    presses.extend(keys(&"a@example.com".chars().map(Key::Char).collect::<Vec<_>>()));
    presses.extend(keys(&[Key::Enter, Key::Down, Key::Down, Key::Enter, Key::Save, Key::Char('q')]));
    let ran = place.edit_on_screen(presses);
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    let saved = place.read_settings().expect("saved");
    assert_eq!(saved, "# mine\nauthor = \"Alba <a@example.com>\"\nconfig_editor = \"text\"\n");
    assert_eq!(config::config_editor(&saved), Ok(ConfigEditor::Text));
    assert!(ran.out.contains("  config_editor      text\n"), "the new settings are printed: {}", ran.out);
    assert!(ran.screen.last_frame.contains("saved"));
}

#[test]
fn a_new_file_starts_with_the_comment_line() {
    let place = Place::new();
    let ran = place.edit_on_screen(keys(&[Key::Down, Key::Down, Key::Enter, Key::Char('q'), Key::Char('s')]));
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    let saved = place.read_settings().expect("saved");
    assert!(saved.starts_with("# metadata settings") && saved.ends_with("\nrepo_git_identity = true\n"), "{saved}");
}

#[test]
fn a_file_changed_meanwhile_is_not_overwritten() {
    let place = Place::new();
    place.write_settings("author = \"Alba\"\n");
    let mut presses = keys(&[Key::Down, Key::Down, Key::Enter]);
    presses.push(Press::Overwrite("author = \"Someone else\"\n"));
    presses.extend(keys(&[Key::Save, Key::Char('q'), Key::Char('d')]));
    let ran = place.edit_on_screen(presses);
    let form = ran.screen.form.as_ref().expect("the screen ran");
    assert!(form.is_changed(), "the change is kept on the screen");
    assert_eq!(place.read_settings().as_deref(), Some("author = \"Someone else\"\n"));
    assert!(ran.err.starts_with("note: nothing was changed"), "{}", ran.err);
}

#[test]
fn the_screen_shows_the_variable_and_ignored_lines() {
    let place = Place::new();
    place.write_settings("autor = \"typo\"\n");
    let script = Script { presses: keys(&[Key::Char('q')]), ..Script::default() };
    let ran = place.run(&["--config", "edit"], &[("METADATA_AUTHOR", "Vera")], script);
    assert!(ran.screen.last_frame.contains("METADATA_AUTHOR is set, so new headers name Vera"));
    assert!(ran.screen.last_frame.contains("line 1 is ignored: there is no setting 'autor'"));
}

#[test]
fn a_screen_that_fails_is_reported() {
    let place = Place::new();
    let ran = place.edit_on_screen(Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("cannot show the settings screen: the test ran out of keys"), "{}", ran.err);
}

#[test]
fn the_real_screen_needs_a_terminal() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
    command.env("METADATA_CONFIG", dir.path().join("config.toml")).args(["--config", "edit"]);
    command.assert().code(1).stderr(contains("needs a terminal; metadata --config edit text opens your text editor"));
}
