// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 18:55:29.469317
//+ Revised: 	2026/11/28 21:50:11.296529
// -----------------------------------------------------------------------------

//! What a command may use besides its arguments and output streams: the environment, a way to ask the user, a
//! text editor and the settings screen.
//!
//! All are passed in, so tests can run every path, the first-run question and `--config edit` included, without
//! touching the real environment, a terminal or an editor.

use std::io;
use std::path::Path;

use crate::cli::tui::SettingsScreen;
use crate::platform;

/// Asks the user a question and returns their answer: `None` when nobody can answer (no terminal, end of input).
pub trait Prompt {
    fn ask(&mut self, question: &str) -> io::Result<Option<String>>;
}

/// The real terminal: asks on stderr and reads stdin, but only when both are a terminal, so hooks, pipes and scripts
/// are never left waiting for an answer.
pub struct Terminal;

impl Prompt for Terminal {
    fn ask(&mut self, question: &str) -> io::Result<Option<String>> {
        if platform::is_interactive() { platform::ask(question) } else { Ok(None) }
    }
}

/// Opens a file in a text editor and returns once the editor is closed.
pub trait Editor {
    /// Runs the editor's `command` line on `file`; an editor that can't start or that fails is an error.
    fn edit(&mut self, command: &str, file: &Path) -> io::Result<()>;
}

/// The user's own editor, run in this terminal.
pub struct SystemEditor;

impl Editor for SystemEditor {
    fn edit(&mut self, command: &str, file: &Path) -> io::Result<()> {
        platform::run_editor(command, file)
    }
}

/// The environment variables, the prompt and the editor a command runs with.
pub struct Context<'a> {
    /// Reads an environment variable.
    pub var: &'a dyn Fn(&str) -> Option<String>,
    pub prompt: &'a mut dyn Prompt,
    pub editor: &'a mut dyn Editor,
    pub screen: &'a mut dyn SettingsScreen,
}
