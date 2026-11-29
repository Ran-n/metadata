/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 18:50:40.964468
+ Revised: 	2026/11/29 20:09:37.637462
*/

//! The settings file as text: a small TOML subset with five keys.
//!
//! - `author = "Name <email>"`: the author new headers name.
//! - `repo_git_identity = true`: name the repository's own git identity instead, where it has one.
//! - `config_editor = "tui"`: what `metadata --config edit` opens, the settings screen (`"tui"`) or a text editor
//!   (`"text"`).
//! - `check_automatically = true`: check for a new release once a day, when run in a terminal (`updates`).
//! - `skipped_version = "1.2.3"`: a release the user doesn't want to hear about (`updates`).
//!
//! Only the line of the key being set is rewritten; every other line (comments, other keys) is kept as it is.

use std::fmt;

mod ignored;
mod syntax;
mod updates;

pub use ignored::{Ignored, ignored};
use syntax::{key_line, parse_string, quote, with_line, without_comment};
use updates::{CHECK_AUTOMATICALLY, SKIPPED_VERSION};
pub use updates::{check_automatically, skipped_version, with_check_automatically, with_skipped_version};

/// The key that holds the author of new headers.
const AUTHOR: &str = "author";
/// The key that turns on the repository's git identity.
const REPO_GIT_IDENTITY: &str = "repo_git_identity";
/// The key that chooses what `--config edit` opens.
const CONFIG_EDITOR: &str = "config_editor";
/// Every key the settings know.
const KEYS: [&str; 5] = [AUTHOR, REPO_GIT_IDENTITY, CONFIG_EDITOR, CHECK_AUTOMATICALLY, SKIPPED_VERSION];
/// What `metadata --config edit` opens when there is no settings file yet: every key, commented out. Its first line
/// also starts a settings file that a flag writes from scratch.
pub const TEMPLATE: &str = "\
# metadata settings: see them with metadata --config, change them with metadata --config edit
# Remove the # in front of a setting to use it.

# The author new headers name.
# author = \"Name <email>\"

# true: a file in a repository whose own .git/config sets user.name (and user.email) gets that author instead.
# repo_git_identity = false

# What metadata --config edit opens: \"tui\", the settings screen, or \"text\", this file in $VISUAL or $EDITOR.
# config_editor = \"tui\"

# false: never look for a new release on your own; metadata --update still does.
# check_automatically = true

# A release you don't want to hear about until a newer one: metadata --update skip sets it.
# skipped_version = \"1.2.3\"
";

/// Whether a repository's own git identity comes before the saved author.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
}

/// What `metadata --config edit` opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigEditor {
    /// The settings screen in the terminal.
    Tui,
    /// The settings file in the user's text editor.
    Text,
}

impl ConfigEditor {
    /// The value as the settings file and the command line write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tui => "tui",
            Self::Text => "text",
        }
    }
}

/// A line that doesn't hold what its key needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLine {
    /// 1-based.
    pub line: usize,
    /// How the line should read.
    pub expected: &'static str,
}

impl fmt::Display for BadLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} should read {}", self.line, self.expected)
    }
}

/// Everything a settings file sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub author: Option<String>,
    pub repo_git_identity: Switch,
    pub config_editor: ConfigEditor,
    pub check_automatically: Switch,
    pub skipped_version: Option<String>,
}

impl Default for Settings {
    /// What a missing settings file means.
    fn default() -> Self {
        Self {
            author: None,
            repo_git_identity: Switch::Off,
            config_editor: ConfigEditor::Tui,
            check_automatically: Switch::On,
            skipped_version: None,
        }
    }
}

/// Every setting in `text`, or the first line that doesn't hold what its key needs.
pub fn parse(text: &str) -> Result<Settings, BadLine> {
    Ok(Settings {
        author: author(text)?,
        repo_git_identity: repo_git_identity(text)?,
        config_editor: config_editor(text)?,
        check_automatically: check_automatically(text)?,
        skipped_version: skipped_version(text)?,
    })
}

/// `text` with the settings that differ between `old` and `new` rewritten, each on its own line; a cleared author
/// leaves its line as it was, and a cleared skip removes its line.
pub fn with_changes(text: &str, old: &Settings, new: &Settings) -> String {
    let mut text = text.to_owned();
    if let Some(author) = new.author.as_deref().filter(|_| new.author != old.author) {
        text = with_author(&text, author);
    }
    if new.repo_git_identity != old.repo_git_identity {
        text = with_repo_git_identity(&text, new.repo_git_identity);
    }
    if new.config_editor != old.config_editor {
        text = with_config_editor(&text, new.config_editor);
    }
    if new.check_automatically != old.check_automatically {
        text = with_check_automatically(&text, new.check_automatically);
    }
    if new.skipped_version != old.skipped_version {
        text = with_skipped_version(&text, new.skipped_version.as_deref());
    }
    text
}

/// The author the settings name, or `None` when there is no `author` line.
pub fn author(text: &str) -> Result<Option<String>, BadLine> {
    let Some((index, value)) = key_line(text, AUTHOR) else { return Ok(None) };
    let bad = BadLine { line: index + 1, expected: "author = \"Name <email>\"" };
    parse_string(value).map(Some).ok_or(bad)
}

/// Whether the repository's git identity comes first; off when the line is missing.
pub fn repo_git_identity(text: &str) -> Result<Switch, BadLine> {
    let Some((index, value)) = key_line(text, REPO_GIT_IDENTITY) else { return Ok(Switch::Off) };
    let bad = BadLine { line: index + 1, expected: "repo_git_identity = true (or false)" };
    match without_comment(value) {
        "true" => Ok(Switch::On),
        "false" => Ok(Switch::Off),
        _ => Err(bad),
    }
}

/// What `--config edit` opens; the settings screen when the line is missing.
pub fn config_editor(text: &str) -> Result<ConfigEditor, BadLine> {
    let Some((index, value)) = key_line(text, CONFIG_EDITOR) else { return Ok(ConfigEditor::Tui) };
    let bad = BadLine { line: index + 1, expected: "config_editor = \"tui\" (or \"text\")" };
    match parse_string(value).as_deref() {
        Some("tui") => Ok(ConfigEditor::Tui),
        Some("text") => Ok(ConfigEditor::Text),
        _ => Err(bad),
    }
}

/// `text` with its `author` line set to `author`.
pub fn with_author(text: &str, author: &str) -> String {
    with_line(text, AUTHOR, &quote(author))
}

/// `text` with its `repo_git_identity` line set to `switch`.
pub fn with_repo_git_identity(text: &str, switch: Switch) -> String {
    with_line(text, REPO_GIT_IDENTITY, if switch == Switch::On { "true" } else { "false" })
}

/// `text` with its `config_editor` line set to `editor`.
pub fn with_config_editor(text: &str, editor: ConfigEditor) -> String {
    with_line(text, CONFIG_EDITOR, &quote(editor.name()))
}
