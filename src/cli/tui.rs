/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:10.940054
+ Revised: 	2026/11/29 20:09:37.150048
*/

//! The settings screen in the terminal: draws a [`Form`] and feeds it the keys pressed.
//!
//! It sets no colours, only bold, dim and reversed text, so it reads the same on light and dark terminal themes.
//! The loop runs on any ratatui backend with any source of keys, so tests drive the real loop on a test backend.

use std::io::{self, IsTerminal};

use ratatui::backend::Backend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};

use super::form::{Effect, Field, Form, Key, Mode, Status};
use crate::model::config::Settings;

/// The width of the label column, so the values line up.
const LABEL_WIDTH: usize = 21;
/// The line of the first setting row: under the title, the path and a blank line.
const FIRST_ROW: u16 = 3;
/// The marker in front of the row in focus, and the blank in front of the others.
const MARKER: &str = "> ";

/// What the screen asks of the program: saving the settings, and checking for updates.
pub trait Actions {
    /// Saves `settings`, or says why it couldn't.
    fn save(&mut self, settings: &Settings) -> Result<(), String>;

    /// Looks for a new release, with `settings` as edited so far, and returns the line saying where this copy stands.
    fn check_updates(&mut self, settings: &Settings) -> String;
}

/// A function that saves is all a screen without update rows needs.
impl<F: FnMut(&Settings) -> Result<(), String>> Actions for F {
    fn save(&mut self, settings: &Settings) -> Result<(), String> {
        self(settings)
    }

    fn check_updates(&mut self, _settings: &Settings) -> String {
        "updates can't be checked from here".to_owned()
    }
}

/// What the screen saves and checks with.
pub type Save<'a> = &'a mut dyn Actions;

/// Shows `form` until the user leaves, saving through `save` whenever they ask.
pub trait SettingsScreen {
    fn edit(&mut self, form: Form, save: Save<'_>) -> io::Result<()>;
}

/// The real terminal: its alternate screen in raw mode, given back as it was on the way out.
pub struct Tui;

impl SettingsScreen for Tui {
    fn edit(&mut self, form: Form, save: Save<'_>) -> io::Result<()> {
        if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
            let why = "it needs a terminal; metadata --config edit text opens your text editor instead";
            return Err(io::Error::other(why));
        }
        let mut terminal = ratatui::try_init()?;
        let result = run_loop(&mut terminal, form, save, &mut || event::read().map(key_of));
        let restored = ratatui::try_restore();
        result?;
        restored
    }
}

/// Draws `form`, reads a key, applies it and saves when asked, until the form says to quit; returns the form as it
/// ended. `next_key` gives `None` for an event that isn't a key (a resize), which only redraws.
pub fn run_loop<B: Backend>(
    terminal: &mut Terminal<B>,
    mut form: Form,
    save: Save<'_>,
    next_key: &mut dyn FnMut() -> io::Result<Option<Key>>,
) -> io::Result<Form> {
    loop {
        terminal.draw(|frame| draw(frame, &form)).map_err(|error| io::Error::other(error.to_string()))?;
        let Some(key) = next_key()? else { continue };
        let effect = match form.handle(key) {
            Effect::Save => form.saved(save.save(form.settings())),
            Effect::CheckUpdates => {
                form.checking();
                terminal.draw(|frame| draw(frame, &form)).map_err(|error| io::Error::other(error.to_string()))?;
                let line = save.check_updates(form.settings());
                form.checked(line);
                Effect::Nothing
            }
            other => other,
        };
        if effect == Effect::Quit {
            return Ok(form);
        }
    }
}

/// The key a terminal event means: only presses count (Windows also reports releases). Ctrl+S saves and Ctrl+C
/// counts as Escape, since raw mode turns it into a key.
pub fn key_of(event: Event) -> Option<Key> {
    let Event::Key(KeyEvent { code, modifiers, kind: KeyEventKind::Press, .. }) = event else { return None };
    if modifiers.contains(KeyModifiers::CONTROL) {
        return match code {
            KeyCode::Char('s') => Some(Key::Save),
            KeyCode::Char('c') => Some(Key::Escape),
            _ => None,
        };
    }
    Some(match code {
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Escape,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Char(typed) => Key::Char(typed),
        _ => return None,
    })
}

/// The whole screen: title, path, the rows, the help for the row in focus and the notes; at the bottom the status
/// and the keys.
pub fn draw(frame: &mut Frame<'_>, form: &Form) {
    let [body, status, keys] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1), Constraint::Length(1)]).areas(frame.area());
    frame.render_widget(Paragraph::new(body_lines(form)), body);
    frame.render_widget(Paragraph::new(status_line(form)), status);
    frame.render_widget(Paragraph::new(key_line(form)), keys);
    if let Some(position) = cursor(form, body) {
        frame.set_cursor_position(position);
    }
}

fn body_lines(form: &Form) -> Vec<Line<'static>> {
    let dim = Style::new().add_modifier(Modifier::DIM);
    let mut lines = vec![
        Line::styled("metadata settings", Style::new().add_modifier(Modifier::BOLD)),
        Line::styled(form.about().path.clone(), dim),
        Line::default(),
    ];
    lines.extend(form.fields().iter().map(|&field| row(form, field)));
    lines.extend([Line::default(), Line::styled(form.focus().help(), dim)]);
    lines.extend(form.about().notes.iter().map(|note| Line::styled(note.clone(), dim)));
    if let Some((title, rest)) = form.about().program.split_first() {
        lines.extend([
            Line::default(),
            Line::styled(format!("About: {title}"), Style::new().add_modifier(Modifier::BOLD)),
        ]);
        lines.extend(rest.iter().map(|line| Line::styled(line.clone(), dim)));
    }
    lines
}

/// A setting's row: the marker, its label and value, and whether the value isn't saved yet.
fn row(form: &Form, field: Field) -> Line<'static> {
    let focused = form.focus() == field;
    let value = match form.mode() {
        Mode::Typing(line) if focused => line.text().to_owned(),
        _ => form.value(field),
    };
    let marker = if focused { MARKER } else { "  " };
    let mut spans = vec![Span::raw(format!("{marker}{:<LABEL_WIDTH$}{value}", field.label()))];
    if form.is_field_changed(field) {
        spans.push(Span::styled("  (not saved)", Style::new().add_modifier(Modifier::DIM)));
    }
    let style = if focused { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() };
    Line::from(spans).style(style)
}

fn status_line(form: &Form) -> Line<'static> {
    match form.status() {
        Some(Status::Info(text)) => Line::raw(text.clone()),
        Some(Status::Error(text)) => Line::styled(format!("error: {text}"), Style::new().add_modifier(Modifier::BOLD)),
        None => Line::default(),
    }
}

/// The keys that work now; save is dimmed while there is nothing to save.
fn key_line(form: &Form) -> Line<'static> {
    let dim = Style::new().add_modifier(Modifier::DIM);
    match form.mode() {
        Mode::Browsing => {
            let save = if form.is_changed() { Style::new() } else { dim };
            let spans = ["↑↓ move  Enter change  ", "s save", "  q quit"];
            Line::from(vec![Span::raw(spans[0]), Span::styled(spans[1], save), Span::raw(spans[2])])
        }
        Mode::Typing(_) => Line::raw("Enter keep  Esc undo  ←→ Home End move  Ctrl+S keep and save"),
        Mode::Leaving => Line::raw("Changes not saved:  s save and quit  d discard and quit  Esc stay"),
    }
}

/// Where the terminal's cursor goes: after the typed text's character under the cursor, while typing.
fn cursor(form: &Form, body: Rect) -> Option<Position> {
    let Mode::Typing(line) = form.mode() else { return None };
    let before: String = line.text().chars().take(line.cursor()).collect();
    let row = form.fields().iter().position(|&field| field == form.focus()).unwrap_or_default();
    let column = MARKER.len() + LABEL_WIDTH + Line::raw(before).width();
    let x = body.x.saturating_add(u16::try_from(column).unwrap_or(u16::MAX));
    let y = body.y.saturating_add(FIRST_ROW).saturating_add(u16::try_from(row).unwrap_or(u16::MAX));
    Some(Position::new(x, y))
}
