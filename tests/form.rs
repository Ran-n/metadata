/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:11.109739
+ Revised: 	2026/11/29 20:09:51.334801
*/

//! The settings screen's state with no terminal: moving between rows, switching and typing values in place, saving,
//! and leaving with changes not saved.

use metadata::cli::form::{About, Edited, Effect, Field, Form, Key, Line, Mode, Status};
use metadata::model::config::{ConfigEditor, Settings, Switch};

fn form() -> Form {
    let saved = Settings { author: Some("Alba".into()), ..Settings::default() };
    Form::new(saved, About::default())
}

fn press(form: &mut Form, keys: &[Key]) -> Vec<Effect> {
    keys.iter().map(|&key| form.handle(key)).collect()
}

fn typed(text: &str) -> Vec<Key> {
    text.chars().map(Key::Char).collect()
}

// ---- moving and switching ----

#[test]
fn the_arrows_and_j_k_move_between_rows_and_stop_at_the_ends() {
    let mut form = form();
    assert_eq!(form.focus(), Field::Name);
    press(&mut form, &[Key::Up, Key::Down, Key::Char('j'), Key::Down]);
    assert_eq!(form.focus(), Field::ConfigEditor);
    press(&mut form, &[Key::Char('k')]);
    assert_eq!(form.focus(), Field::RepoGitIdentity);
}

#[test]
fn enter_or_space_flips_a_switch_and_flipping_back_is_no_change() {
    let mut form = form();
    press(&mut form, &[Key::Down, Key::Down, Key::Enter, Key::Down, Key::Char(' ')]);
    assert_eq!(form.settings().repo_git_identity, Switch::On);
    assert_eq!(form.settings().config_editor, ConfigEditor::Text);
    assert_eq!((form.value(Field::RepoGitIdentity), form.value(Field::ConfigEditor)), ("on".into(), "text".into()));
    assert!(form.is_field_changed(Field::RepoGitIdentity) && !form.is_field_changed(Field::Name));
    press(&mut form, &[Key::Enter, Key::Up, Key::Enter]);
    assert!(!form.is_changed());
}

#[test]
fn an_unset_author_reads_not_set() {
    let form = Form::new(Settings::default(), About::default());
    assert_eq!((form.value(Field::Name), form.value(Field::Email)), ("not set".into(), "not set".into()));
}

// ---- typing in place ----

#[test]
fn enter_types_the_name_in_place_and_enter_keeps_it() {
    let mut form = form();
    form.handle(Key::Enter);
    assert_eq!(form.mode(), &Mode::Typing(Line::new("Alba")));
    press(&mut form, &typed(" Ruiz "));
    assert_eq!(form.handle(Key::Enter), Effect::Nothing);
    assert_eq!(form.mode(), &Mode::Browsing);
    assert_eq!(form.settings().author.as_deref(), Some("Alba Ruiz"));
}

#[test]
fn the_email_is_typed_on_its_own_row_and_kept_after_the_name() {
    let mut form = form();
    press(&mut form, &[Key::Down, Key::Enter]);
    assert_eq!(form.mode(), &Mode::Typing(Line::new("")));
    press(&mut form, &typed("a@example.com"));
    form.handle(Key::Enter);
    assert_eq!(form.settings().author.as_deref(), Some("Alba <a@example.com>"));
    assert_eq!((form.value(Field::Name), form.value(Field::Email)), ("Alba".into(), "a@example.com".into()));
    assert!(form.is_field_changed(Field::Email) && !form.is_field_changed(Field::Name));
    press(&mut form, &[Key::Up, Key::Enter, Key::Char('!'), Key::Enter]);
    assert_eq!(form.settings().author.as_deref(), Some("Alba! <a@example.com>"), "a new name keeps the e-mail");
}

#[test]
fn an_empty_email_leaves_the_name_alone() {
    let saved = Settings { author: Some("Alba <a@example.com>".into()), ..Settings::default() };
    let mut form = Form::new(saved, About::default());
    press(&mut form, &[Key::Down, Key::Enter, Key::Home]);
    press(&mut form, &[Key::Delete; 13]);
    form.handle(Key::Enter);
    assert_eq!(form.settings().author.as_deref(), Some("Alba"));
    assert_eq!(form.value(Field::Email), "not set");
}

#[test]
fn the_email_waits_for_a_name() {
    let mut form = Form::new(Settings::default(), About::default());
    press(&mut form, &[Key::Down, Key::Enter]);
    assert!(matches!(form.status(), Some(Status::Error(error)) if error.contains("type the name first")));
    assert_eq!(form.mode(), &Mode::Browsing);
}

#[test]
fn angle_brackets_are_refused_in_either_part() {
    for keys in [vec![Key::Enter, Key::Char('<')], vec![Key::Down, Key::Enter, Key::Char('>')]] {
        let mut form = form();
        press(&mut form, &keys);
        form.handle(Key::Enter);
        assert!(matches!(form.status(), Some(Status::Error(error)) if error.contains("< and >")), "{keys:?}");
        assert!(matches!(form.mode(), Mode::Typing(_)));
    }
}

#[test]
fn escape_drops_what_was_typed() {
    let mut form = form();
    press(&mut form, &[Key::Enter, Key::Backspace, Key::Escape]);
    assert_eq!((form.mode(), form.is_changed()), (&Mode::Browsing, false));
}

#[test]
fn a_blank_author_is_refused_and_typing_goes_on() {
    let mut form = form();
    press(&mut form, &[Key::Enter, Key::Home, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Char(' ')]);
    form.handle(Key::Enter);
    assert!(matches!(form.status(), Some(Status::Error(error)) if error.contains("can't be blank")));
    assert!(matches!(form.mode(), Mode::Typing(_)));
    form.handle(Key::Char('B'));
    assert_eq!(form.status(), None, "the message lasts until the next key");
}

#[test]
fn ctrl_s_while_typing_keeps_the_author_and_saves() {
    let mut form = form();
    press(&mut form, &[Key::Enter, Key::Char('!')]);
    assert_eq!(form.handle(Key::Save), Effect::Save);
    assert_eq!(form.settings().author.as_deref(), Some("Alba!"));
}

#[test]
fn the_cursor_moves_inserts_and_deletes_by_character() {
    let mut line = Line::new("añb");
    assert_eq!(line.cursor(), 3);
    for key in [Key::Left, Key::Backspace, Key::Char('x'), Key::Home, Key::Delete, Key::End, Key::Right] {
        assert_eq!(line.apply(key), Edited::Typing);
    }
    assert_eq!((line.text(), line.cursor()), ("xb", 2));
    for key in [Key::Home, Key::Backspace, Key::Left, Key::End, Key::Delete, Key::Up] {
        line.apply(key);
    }
    assert_eq!((line.text(), line.cursor()), ("xb", 2), "nothing to remove or move past at either end");
    assert_eq!(line.apply(Key::Enter), Edited::Done);
    assert_eq!(line.apply(Key::Escape), Edited::Cancelled);
}

// ---- saving and leaving ----

#[test]
fn s_saves_only_when_something_changed() {
    let mut form = form();
    assert_eq!(form.handle(Key::Char('s')), Effect::Nothing);
    assert_eq!(form.status(), Some(&Status::Info("nothing to save".into())));
    press(&mut form, &[Key::Down, Key::Down, Key::Enter]);
    assert_eq!(form.handle(Key::Char('s')), Effect::Save);
    assert_eq!(form.saved(Ok(())), Effect::Nothing);
    assert_eq!(form.status(), Some(&Status::Info("saved".into())));
    assert!(!form.is_changed(), "what was saved is the new starting point");
}

#[test]
fn a_failed_save_keeps_the_changes_and_says_why() {
    let mut form = form();
    press(&mut form, &[Key::Down, Key::Down, Key::Enter, Key::Save]);
    assert_eq!(form.saved(Err("disk full".into())), Effect::Nothing);
    assert_eq!(form.status(), Some(&Status::Error("disk full".into())));
    assert!(form.is_changed());
}

#[test]
fn quitting_without_changes_just_quits() {
    for key in [Key::Char('q'), Key::Escape] {
        assert_eq!(form().handle(key), Effect::Quit);
    }
}

#[test]
fn quitting_with_changes_asks_first() {
    let mut form = form();
    press(&mut form, &[Key::Down, Key::Down, Key::Enter]);
    assert_eq!(form.handle(Key::Char('q')), Effect::Nothing);
    assert_eq!(form.mode(), &Mode::Leaving);
    assert_eq!(form.handle(Key::Char('x')), Effect::Nothing, "other keys wait for an answer");
    assert_eq!(form.handle(Key::Escape), Effect::Nothing);
    assert_eq!(form.mode(), &Mode::Browsing, "Escape stays");
    press(&mut form, &[Key::Escape]);
    assert_eq!(form.handle(Key::Char('d')), Effect::Quit, "d discards");
}

#[test]
fn save_and_quit_quits_only_once_saved() {
    let mut form = form();
    press(&mut form, &[Key::Down, Key::Down, Key::Enter, Key::Escape]);
    assert_eq!(form.handle(Key::Char('s')), Effect::Save);
    assert_eq!(form.saved(Err("disk full".into())), Effect::Nothing, "a failed save stays to say so");
    press(&mut form, &[Key::Escape]);
    assert_eq!(form.handle(Key::Save), Effect::Save);
    assert_eq!(form.saved(Ok(())), Effect::Quit);
}

#[test]
fn every_row_has_a_label_and_a_help_line() {
    for field in Field::ALL {
        assert!(!field.label().is_empty() && field.help().ends_with('.'), "{field:?}");
    }
}

#[test]
fn keys_with_no_meaning_on_a_row_do_nothing() {
    let mut form = form();
    for key in [Key::Left, Key::Right, Key::Home, Key::End, Key::Backspace, Key::Delete, Key::Char('x')] {
        assert_eq!(form.handle(key), Effect::Nothing, "{key:?}");
    }
    assert_eq!((form.focus(), form.mode(), form.is_changed()), (Field::Name, &Mode::Browsing, false));
}

#[test]
fn update_rows_show_only_with_updates_and_the_last_one_is_as_far_as_down_goes() {
    let form = Form::new(Settings::default(), About::default());
    assert_eq!(form.fields(), &Field::WITHOUT_UPDATES);
    let mut form = form.with_updates("not checked yet".into());
    assert_eq!(form.fields(), &Field::ALL);
    press(&mut form, &[Key::Down; 10]);
    assert_eq!((form.focus(), form.value(Field::Updates)), (Field::Updates, "not checked yet".to_owned()));
}

#[test]
fn enter_on_updates_asks_for_a_check_and_the_answer_replaces_the_line() {
    let mut form = Form::new(Settings::default(), About::default()).with_updates("not checked yet".into());
    press(&mut form, &[Key::Down; 6]);
    assert_eq!(form.handle(Key::Enter), Effect::CheckUpdates);
    form.checking();
    assert_eq!(form.status(), Some(&Status::Info("looking for a new release…".into())));
    form.checked("metadata 9.0.0 is available".into());
    assert_eq!((form.value(Field::Updates), form.status()), ("metadata 9.0.0 is available".into(), None));
    assert!(!form.is_changed(), "a check changes no setting");
}

#[test]
fn the_daily_check_flips_and_a_skip_is_cleared_but_nothing_is_cleared_twice() {
    let saved = Settings { skipped_version: Some("9.0.0".into()), ..Settings::default() };
    let mut form = Form::new(saved, About::default()).with_updates(String::new());
    press(&mut form, &[Key::Down, Key::Down, Key::Down, Key::Down, Key::Enter]);
    assert_eq!(form.value(Field::CheckAutomatically), "off");
    press(&mut form, &[Key::Down]);
    assert_eq!(form.value(Field::SkippedVersion), "9.0.0");
    press(&mut form, &[Key::Enter]);
    assert_eq!(form.value(Field::SkippedVersion), "none");
    assert!(form.is_field_changed(Field::SkippedVersion) && form.is_field_changed(Field::CheckAutomatically));
    press(&mut form, &[Key::Enter]);
    assert_eq!(form.status(), Some(&Status::Info("no release is skipped".into())));
}
