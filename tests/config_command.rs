// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:23:10.631081
//+ Revised: 	2026/11/28 21:50:11.406333
// -----------------------------------------------------------------------------

//! `--config` and `--config edit` in-process: the summary of every setting, and editing a copy that replaces the
//! settings only when it reads correctly. The editor and the answers are scripted.

#[path = "support/config_run.rs"]
#[expect(dead_code, reason = "the support is shared by the --config tests, and each uses only part of it")]
mod support;

use std::fs;
use std::process::ExitCode;

use metadata::platform::{Family, editor_command};
use support::{Place, Script, Step};

// ---- --config ----

#[test]
fn without_a_file_every_setting_shows_its_default() {
    let place = Place::new();
    let ran = place.show(&[]);
    assert_eq!(ran.code, ExitCode::SUCCESS);
    let expected = format!(
        "{}  (not created yet)\n  author             not set: the first -c asks for it\n  repo_git_identity  false\n  config_editor      tui\n",
        place.settings().display()
    );
    assert_eq!(ran.out, expected);
    assert!(place.read_settings().is_none(), "showing creates nothing");
}

#[test]
fn the_file_values_the_variable_and_ignored_lines_are_shown() {
    let place = Place::new();
    place.write_settings("author = \"Alba\"\nrepo_git_identity = true\nautor = \"typo\"\nauthor = \"Again\"\nhello\n");
    let ran = place.show(&[("METADATA_AUTHOR", "Vera")]);
    let lines: Vec<&str> = ran.out.lines().collect();
    assert_eq!(lines[0], place.settings().display().to_string());
    assert_eq!(
        &lines[1..],
        [
            "  author             Alba",
            "                     (METADATA_AUTHOR overrides it with Vera)",
            "  repo_git_identity  true",
            "  config_editor      tui",
            "  line 3 is ignored: there is no setting 'autor'",
            "  line 4 is ignored: line 1 already sets author",
            "  line 5 is ignored: it isn't a setting (key = value)",
        ]
    );
}

#[test]
fn broken_settings_are_an_error() {
    let place = Place::new();
    place.write_settings("# mine\nauthor = Alba\n");
    let ran = place.show(&[]);
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("line 2 should read author = \"Name <email>\""), "{}", ran.err);
}

// ---- --config edit ----

#[test]
fn a_first_edit_starts_from_every_setting_commented_out_and_saves_the_result() {
    let place = Place::new();
    let ran = place.edit(vec![Step::Save("author = \"Alba <a@example.com>\"\n")], Vec::new());
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    let template = &ran.editor.opened_with[0];
    assert!(template.contains("# author = \"Name <email>\"\n") && template.contains("# repo_git_identity = false\n"));
    assert_eq!(place.read_settings().as_deref(), Some("author = \"Alba <a@example.com>\"\n"));
    assert!(ran.out.contains("  author             Alba <a@example.com>\n"), "{}", ran.out);
    assert!(!place.draft().exists(), "the edited copy is removed");
}

#[test]
fn the_editor_gets_a_copy_of_the_current_settings() {
    let place = Place::new();
    place.write_settings("# mine\nauthor = \"Alba\"\n");
    let ran = place.edit(vec![Step::Save("# mine\nauthor = \"Alba\"\nrepo_git_identity = true\n")], Vec::new());
    assert_eq!(ran.editor.opened_with, ["# mine\nauthor = \"Alba\"\n"]);
    assert_eq!(place.read_settings().as_deref(), Some("# mine\nauthor = \"Alba\"\nrepo_git_identity = true\n"));
}

#[test]
fn closing_without_changes_writes_nothing() {
    let place = Place::new();
    let ran = place.edit(vec![Step::Close], Vec::new());
    assert_eq!(ran.code, ExitCode::SUCCESS);
    assert!(ran.err.starts_with("note: nothing was changed in "), "{}", ran.err);
    assert!(place.read_settings().is_none() && !place.draft().exists());
}

#[test]
fn a_mistake_is_shown_and_can_be_fixed_in_the_editor() {
    let place = Place::new();
    place.write_settings("author = \"Alba\"\n");
    let ran = place.edit(vec![Step::Save("author = Bea\n"), Step::Save("author = \"Bea\"\n")], vec![Some("")]);
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    assert_eq!(ran.editor.opened_with[1], "author = Bea\n", "the second opening keeps the mistake to fix");
    assert!(ran.prompt.questions[0].contains("line 1 should read author = \"Name <email>\"\nEdit again? [Y/n] "));
    assert_eq!(place.read_settings().as_deref(), Some("author = \"Bea\"\n"));
}

#[test]
fn declining_to_fix_a_mistake_or_nobody_to_ask_leaves_the_settings() {
    for answer in [Some("n"), Some(" No "), None] {
        let place = Place::new();
        place.write_settings("author = \"Alba\"\n");
        let ran = place.edit(vec![Step::Save("repo_git_identity = yes\n")], vec![answer]);
        assert_eq!(ran.code, ExitCode::FAILURE, "{answer:?}");
        assert!(ran.err.contains("was left as it was: in the edited copy, line 1 should read"), "{}", ran.err);
        assert_eq!(place.read_settings().as_deref(), Some("author = \"Alba\"\n"));
        assert!(!place.draft().exists());
    }
}

#[test]
fn an_editor_that_fails_leaves_the_settings() {
    let place = Place::new();
    place.write_settings("author = \"Alba\"\n");
    let ran = place.edit(vec![Step::Fail], Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("the settings were left as they were"), "{}", ran.err);
    assert_eq!(place.read_settings().as_deref(), Some("author = \"Alba\"\n"));
    assert!(!place.draft().exists());
}

#[test]
fn an_editor_that_deletes_the_copy_leaves_the_settings() {
    let place = Place::new();
    place.write_settings("author = \"Alba\"\n");
    let ran = place.edit(vec![Step::Delete], Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("cannot read") && ran.err.contains("config.edit.toml"), "{}", ran.err);
    assert_eq!(place.read_settings().as_deref(), Some("author = \"Alba\"\n"));
}

#[test]
fn a_second_edit_at_the_same_time_is_refused() {
    let place = Place::new();
    place.write_settings("author = \"Alba\"\n");
    fs::write(place.draft(), "someone's edit\n").expect("written");
    let ran = place.edit(Vec::new(), Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("already being edited"), "{}", ran.err);
    assert_eq!(fs::read_to_string(place.draft()).expect("kept"), "someone's edit\n", "the other edit is kept");
}

#[test]
fn a_copy_that_cannot_be_made_leaves_the_settings() {
    let place = Place::new();
    fs::write(
        place.settings().parent().expect("a folder"),
        "a file where the folder goes
",
    )
    .expect("written");
    let ran = place.edit(Vec::new(), Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("config.edit.toml to edit: "), "{}", ran.err);
}

#[test]
fn the_editor_is_visual_then_editor_then_the_systems_own() {
    let place = Place::new();
    let ran = place.run(
        &["--config", "edit", "text"],
        &[("VISUAL", " "), ("EDITOR", "nano")],
        Script { steps: vec![Step::Close], ..Script::default() },
    );
    assert_eq!(ran.editor.commands, ["nano"]);
    let vars = |key: &str| match key {
        "VISUAL" => Some("code --wait".to_owned()),
        "EDITOR" => Some("nano".to_owned()),
        _ => None,
    };
    assert_eq!(editor_command(vars, Family::Unix), "code --wait");
    assert_eq!(editor_command(|_| None, Family::Windows), "notepad");
    assert_eq!(editor_command(|_| None, Family::Unix), "vi");
}
