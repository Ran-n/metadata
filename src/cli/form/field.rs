// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:50:10.888409
//+ Revised: 	2026/11/29 00:04:34.735250
// -----------------------------------------------------------------------------

//! The rows of the settings screen: one per setting, the author split into its name and e-mail, with each row's
//! label, help line and how its value reads.

use crate::model::author;
use crate::model::config::{Settings, Switch};

/// One row of the screen: a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The author's name.
    Name,
    /// The author's e-mail, written after the name as `<email>`.
    Email,
    RepoGitIdentity,
    ConfigEditor,
}

impl Field {
    /// The rows, top to bottom.
    pub const ALL: [Self; 4] = [Self::Name, Self::Email, Self::RepoGitIdentity, Self::ConfigEditor];

    /// The row's name: the setting's key in the settings file, or the part of `author` it holds.
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "author name",
            Self::Email => "author email",
            Self::RepoGitIdentity => "repo_git_identity",
            Self::ConfigEditor => "config_editor",
        }
    }

    /// One line on what the setting does, shown for the row in focus.
    pub fn help(self) -> &'static str {
        match self {
            Self::Name => "The name new headers are signed with. Enter to type it.",
            Self::Email => "The e-mail written as <email> after the name; leave it empty for none. Enter to type it.",
            Self::RepoGitIdentity => {
                "on: a file in a repository whose own .git/config sets user.name gets that author. Enter to switch."
            }
            Self::ConfigEditor => "What metadata --config edit opens: this screen (tui) or your text editor (text).",
        }
    }
}

/// How `field` reads in `settings`.
pub(super) fn value(settings: &Settings, field: Field) -> String {
    match field {
        Field::Name => parts(settings).map_or("not set", |(name, _)| name).to_owned(),
        Field::Email => parts(settings).and_then(|(_, email)| email).unwrap_or("not set").to_owned(),
        Field::RepoGitIdentity if settings.repo_git_identity == Switch::On => "on".to_owned(),
        Field::RepoGitIdentity => "off".to_owned(),
        Field::ConfigEditor => settings.config_editor.name().to_owned(),
    }
}

/// The author's name and e-mail, or `None` when no author is set.
pub(super) fn parts(settings: &Settings) -> Option<(&str, Option<&str>)> {
    settings.author.as_deref().map(author::split)
}

/// The author with `typed` as the `field` part, or why `typed` can't be kept.
pub(super) fn with_typed(settings: &Settings, field: Field, typed: &str) -> Result<String, &'static str> {
    let typed = typed.trim();
    let (name, email) = parts(settings).unwrap_or_default();
    match field {
        _ if typed.contains(['<', '>']) => Err("< and > can't be typed: they mark where the e-mail starts and ends"),
        Field::Name if typed.is_empty() => Err("the name can't be blank: type one, or Esc to keep it"),
        Field::Name => Ok(author::joined(typed, email.unwrap_or_default())),
        _ => Ok(author::joined(name, typed)),
    }
}
