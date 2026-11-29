/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:11.135151
+ Revised: 	2026/11/29 20:09:54.368428
*/

//! The settings screen as drawn: the real loop on a test backend, checked cell by cell, and which terminal events
//! count as which keys.

#[path = "support/config_run.rs"]
#[expect(dead_code, reason = "the support is shared by the --config tests, and these use only its frame helper")]
mod support;

use std::io;

use metadata::cli::form::{About, Field, Form, Key};
use metadata::cli::tui::{draw, key_of, run_loop};
use metadata::model::config::Settings;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use ratatui::layout::Position;
use ratatui::style::{Color, Modifier};
use support::frame_text;

fn form() -> Form {
    let about =
        About { path: "C:\\cfg\\config.toml".into(), notes: vec!["METADATA_AUTHOR is set".into()], ..About::default() };
    Form::new(Settings { author: Some("Alba".into()), ..Settings::default() }, about)
}

fn terminal() -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(70, 14)).expect("a test terminal")
}

/// Draws `form` after `keys` and returns the terminal.
fn drawn(keys: &[Key]) -> Terminal<TestBackend> {
    let mut form = form();
    for &key in keys {
        form.handle(key);
    }
    let mut terminal = terminal();
    terminal.draw(|frame| draw(frame, &form)).expect("drawn");
    terminal
}

fn lines(terminal: &Terminal<TestBackend>) -> Vec<String> {
    frame_text(terminal.backend()).lines().map(str::to_owned).collect()
}

#[test]
fn the_screen_shows_the_path_every_setting_the_help_and_the_keys() {
    let terminal = drawn(&[]);
    let lines = lines(&terminal);
    assert_eq!(
        &lines[..10],
        [
            "metadata settings",
            "C:\\cfg\\config.toml",
            "",
            "> author name          Alba",
            "  author email         not set",
            "  repo_git_identity    off",
            "  config_editor        tui",
            "",
            "The name new headers are signed with. Enter to type it.",
            "METADATA_AUTHOR is set",
        ]
    );
    assert_eq!(lines[13], "↑↓ move  Enter change  s save  q quit");
}

#[test]
fn it_uses_no_colours_so_light_and_dark_themes_both_read() {
    for keys in [&[][..], &[Key::Down, Key::Down, Key::Enter][..], &[Key::Enter][..]] {
        let terminal = drawn(keys);
        for cell in &terminal.backend().buffer().content {
            assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset), "{keys:?}");
        }
    }
}

#[test]
fn the_row_in_focus_is_reversed_and_the_others_are_not() {
    let terminal = drawn(&[Key::Down, Key::Down]);
    let buffer = terminal.backend().buffer();
    assert!(buffer[(5, 5)].modifier.contains(Modifier::REVERSED), "repo_git_identity row");
    assert!(!buffer[(5, 3)].modifier.contains(Modifier::REVERSED), "author name row");
    assert_eq!(lines(&terminal)[5], "> repo_git_identity    off");
}

#[test]
fn save_is_dimmed_until_something_changed_and_changes_are_marked() {
    let before = drawn(&[]);
    let save_cell = |terminal: &Terminal<TestBackend>| terminal.backend().buffer()[(24, 13)].modifier;
    assert!(save_cell(&before).contains(Modifier::DIM));
    let after = drawn(&[Key::Down, Key::Down, Key::Enter]);
    assert!(!save_cell(&after).contains(Modifier::DIM));
    assert_eq!(lines(&after)[5], "> repo_git_identity    on  (not saved)");
}

#[test]
fn typing_shows_the_text_in_place_with_the_cursor_where_it_types() {
    let mut terminal = drawn(&[Key::Enter, Key::Char('!'), Key::Left]);
    assert_eq!(lines(&terminal)[3], "> author name          Alba!", "not kept yet, so not marked as changed");
    assert_eq!(terminal.get_cursor_position().expect("a cursor"), Position::new(27, 3));
    assert!(lines(&terminal)[13].starts_with("Enter keep  Esc undo"));
}

#[test]
fn errors_are_bold_and_leaving_asks_on_the_bottom_line() {
    let terminal = drawn(&[Key::Enter, Key::Home, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Enter]);
    assert!(lines(&terminal)[12].starts_with("error: the name can't be blank"));
    assert!(terminal.backend().buffer()[(0, 12)].modifier.contains(Modifier::BOLD));
    let leaving = drawn(&[Key::Down, Key::Down, Key::Enter, Key::Char('q')]);
    assert_eq!(lines(&leaving)[13], "Changes not saved:  s save and quit  d discard and quit  Esc stay");
    assert_eq!(lines(&drawn(&[Key::Char('s')]))[12], "nothing to save");
}

#[test]
fn the_loop_redraws_on_non_keys_saves_when_asked_and_ends_on_quit() {
    let mut keys =
        vec![None, Some(Key::Down), Some(Key::Down), Some(Key::Enter), Some(Key::Char('s')), Some(Key::Char('q'))]
            .into_iter();
    let mut saved = Vec::new();
    let mut save = |settings: &Settings| {
        saved.push(settings.clone());
        Ok(())
    };
    let form = run_loop(&mut terminal(), form(), &mut save, &mut || Ok(keys.next().expect("a key")))
        .expect("the loop ends on q");
    assert_eq!(saved.len(), 1);
    assert!(!form.is_changed());
}

#[test]
fn the_loop_stops_when_the_keys_fail() {
    let mut save = |_: &Settings| Ok(());
    let error = run_loop(&mut terminal(), form(), &mut save, &mut || Err(io::Error::other("gone")))
        .expect_err("a failed read ends the loop");
    assert_eq!(error.to_string(), "gone");
}

fn event(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
    Event::Key(KeyEvent { code, modifiers, kind, state: KeyEventState::NONE })
}

#[test]
fn presses_count_releases_and_other_events_do_not() {
    let press = |code| key_of(event(code, KeyModifiers::NONE, KeyEventKind::Press));
    let pairs = [
        (KeyCode::Up, Key::Up),
        (KeyCode::Down, Key::Down),
        (KeyCode::Left, Key::Left),
        (KeyCode::Right, Key::Right),
        (KeyCode::Home, Key::Home),
        (KeyCode::End, Key::End),
        (KeyCode::Enter, Key::Enter),
        (KeyCode::Esc, Key::Escape),
        (KeyCode::Backspace, Key::Backspace),
        (KeyCode::Delete, Key::Delete),
        (KeyCode::Char('é'), Key::Char('é')),
    ];
    for (code, key) in pairs {
        assert_eq!(press(code), Some(key), "{code:?}");
    }
    assert_eq!(press(KeyCode::F(1)), None);
    assert_eq!(key_of(event(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Release)), None);
    assert_eq!(key_of(Event::Resize(80, 24)), None);
}

#[test]
fn ctrl_s_saves_and_ctrl_c_is_escape() {
    let ctrl = |letter| key_of(event(KeyCode::Char(letter), KeyModifiers::CONTROL, KeyEventKind::Press));
    assert_eq!((ctrl('s'), ctrl('c'), ctrl('x')), (Some(Key::Save), Some(Key::Escape), None));
}

#[test]
fn a_screen_that_only_saves_says_updates_cannot_be_checked_from_it() {
    let mut keys =
        [Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Enter, Key::Char('q')].into_iter();
    let mut save = |_: &Settings| Ok(());
    let form = form().with_updates("not checked yet".into());
    let form = run_loop(&mut terminal(), form, &mut save, &mut || Ok(keys.next())).expect("the loop ends on q");
    assert_eq!(form.value(Field::Updates), "updates can't be checked from here");
}
