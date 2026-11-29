/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:10.863413
+ Revised: 	2026/11/29 20:09:36.959825
*/

//! The settings screen as state, with no terminal: the settings being edited, the row in focus, what is being typed
//! and what each key does. The screen (`tui`) only draws a `Form` and feeds it keys, so every behaviour here is tested
//! without one.

use crate::model::config::{ConfigEditor, Settings, Switch};

mod field;
mod line;

pub use field::Field;
use field::{parts, value, with_typed};
pub use line::{Edited, Line};

/// A key the screen understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Enter,
    Escape,
    Backspace,
    Delete,
    /// Ctrl+S.
    Save,
    Char(char),
}

/// What the screen is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Moving between rows.
    Browsing,
    /// Typing the author's new name or e-mail in place.
    Typing(Line),
    /// Asked to quit with changes that aren't saved.
    Leaving,
}

/// What the screen must do after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    /// Save [`Form::settings`], then report back with [`Form::saved`].
    Save,
    /// Look for a new release, then report back with [`Form::checked`].
    CheckUpdates,
    Quit,
}

/// The last thing worth telling the user, until the next key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Info(String),
    Error(String),
}

/// Where the settings live and what to know about them, shown under the rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// The settings file's path, as shown.
    pub path: String,
    /// Lines such as "METADATA_AUTHOR overrides it" or an ignored line of the file.
    pub notes: Vec<String>,
    /// The About section, shown last.
    pub program: Vec<String>,
}

/// The settings screen's state.
#[derive(Debug, Clone)]
pub struct Form {
    about: About,
    saved: Settings,
    current: Settings,
    focus: usize,
    mode: Mode,
    status: Option<Status>,
    quit_after_save: bool,
    /// Where this copy stands, on a release build; `None` hides the update rows.
    updates: Option<String>,
}

impl Form {
    /// The screen for the settings `saved` (as they are on disk), with the first row in focus.
    pub fn new(saved: Settings, about: About) -> Self {
        let current = saved.clone();
        let (focus, mode, status) = (0, Mode::Browsing, None);
        Self { about, saved, current, focus, mode, status, quit_after_save: false, updates: None }
    }

    /// The same screen with the update rows, `line` saying where this copy stands.
    #[must_use]
    pub fn with_updates(mut self, line: String) -> Self {
        self.updates = Some(line);
        self
    }

    /// The rows shown, top to bottom.
    pub fn fields(&self) -> &'static [Field] {
        if self.updates.is_some() { &Field::ALL } else { &Field::WITHOUT_UPDATES }
    }

    /// Takes the line a check for updates gave.
    pub fn checked(&mut self, line: String) {
        self.updates = Some(line);
        self.status = None;
    }

    /// Says a check is under way, until it reports back.
    pub fn checking(&mut self) {
        self.status = Some(Status::Info("looking for a new release…".to_owned()));
    }

    pub fn about(&self) -> &About {
        &self.about
    }

    /// The settings as edited so far.
    pub fn settings(&self) -> &Settings {
        &self.current
    }

    pub fn focus(&self) -> Field {
        self.fields()[self.focus]
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    /// Whether anything differs from the saved settings.
    pub fn is_changed(&self) -> bool {
        self.current != self.saved
    }

    /// Whether `field` differs from its saved value.
    pub fn is_field_changed(&self, field: Field) -> bool {
        value(&self.current, field) != value(&self.saved, field)
    }

    /// How `field`'s value reads on the screen.
    pub fn value(&self, field: Field) -> String {
        match (field, &self.updates) {
            (Field::Updates, Some(line)) => line.clone(),
            _ => value(&self.current, field),
        }
    }

    /// Applies `key` and says what the screen must do next.
    pub fn handle(&mut self, key: Key) -> Effect {
        self.status = None;
        match &mut self.mode {
            Mode::Browsing => self.browse(key),
            Mode::Typing(line) => match line.apply(key) {
                Edited::Typing => Effect::Nothing,
                Edited::Done => self.keep_typed(key),
                Edited::Cancelled => {
                    self.mode = Mode::Browsing;
                    Effect::Nothing
                }
            },
            Mode::Leaving => self.leave(key),
        }
    }

    /// Takes the result of the save that [`Effect::Save`] asked for.
    pub fn saved(&mut self, result: Result<(), String>) -> Effect {
        let quit = std::mem::take(&mut self.quit_after_save);
        match result {
            Ok(()) => {
                self.saved = self.current.clone();
                self.status = Some(Status::Info("saved".to_owned()));
                if quit { Effect::Quit } else { Effect::Nothing }
            }
            Err(error) => {
                self.status = Some(Status::Error(error));
                Effect::Nothing
            }
        }
    }

    fn browse(&mut self, key: Key) -> Effect {
        match key {
            Key::Up | Key::Char('k') => self.focus = self.focus.saturating_sub(1),
            Key::Down | Key::Char('j') => self.focus = (self.focus + 1).min(self.fields().len() - 1),
            Key::Enter | Key::Char(' ') => return self.change(),
            Key::Save | Key::Char('s') => return self.save(),
            Key::Escape | Key::Char('q') if self.is_changed() => self.mode = Mode::Leaving,
            Key::Escape | Key::Char('q') => return Effect::Quit,
            _ => {}
        }
        Effect::Nothing
    }

    /// Enter on a row: start typing the name or e-mail, flip a switch, stop skipping, or check for updates. The
    /// e-mail needs a name first.
    fn change(&mut self) -> Effect {
        let part = parts(&self.current);
        match self.focus() {
            Field::Name => self.mode = Mode::Typing(Line::new(part.map(|(name, _)| name).unwrap_or_default())),
            Field::Email if part.is_none() => {
                self.status = Some(Status::Error("type the name first: the e-mail goes after it".to_owned()));
            }
            Field::Email => self.mode = Mode::Typing(Line::new(part.and_then(|(_, email)| email).unwrap_or_default())),
            Field::RepoGitIdentity => self.current.repo_git_identity = flipped(self.current.repo_git_identity),
            Field::ConfigEditor => {
                self.current.config_editor = match self.current.config_editor {
                    ConfigEditor::Tui => ConfigEditor::Text,
                    ConfigEditor::Text => ConfigEditor::Tui,
                };
            }
            Field::CheckAutomatically => self.current.check_automatically = flipped(self.current.check_automatically),
            Field::SkippedVersion if self.current.skipped_version.is_none() => {
                self.status = Some(Status::Info("no release is skipped".to_owned()));
            }
            Field::SkippedVersion => self.current.skipped_version = None,
            Field::Updates => return Effect::CheckUpdates,
        }
        Effect::Nothing
    }

    /// Enter or Ctrl+S while typing: keeps the name or e-mail unless it can't be kept, and Ctrl+S saves too.
    fn keep_typed(&mut self, key: Key) -> Effect {
        let Mode::Typing(line) = &self.mode else { return Effect::Nothing };
        match with_typed(&self.current, self.focus(), line.text()) {
            Ok(author) => self.current.author = Some(author),
            Err(why) => {
                self.status = Some(Status::Error(why.to_owned()));
                return Effect::Nothing;
            }
        }
        self.mode = Mode::Browsing;
        if key == Key::Save { self.save() } else { Effect::Nothing }
    }

    fn save(&mut self) -> Effect {
        if self.is_changed() {
            return Effect::Save;
        }
        self.status = Some(Status::Info("nothing to save".to_owned()));
        Effect::Nothing
    }

    /// The question after quitting with unsaved changes: s saves and quits, d discards them, Escape stays.
    fn leave(&mut self, key: Key) -> Effect {
        match key {
            Key::Save | Key::Char('s') => {
                self.mode = Mode::Browsing;
                self.quit_after_save = true;
                Effect::Save
            }
            Key::Char('d') => Effect::Quit,
            Key::Escape => {
                self.mode = Mode::Browsing;
                Effect::Nothing
            }
            _ => Effect::Nothing,
        }
    }
}

fn flipped(switch: Switch) -> Switch {
    match switch {
        Switch::On => Switch::Off,
        Switch::Off => Switch::On,
    }
}
