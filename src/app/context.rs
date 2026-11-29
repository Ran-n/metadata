/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 18:55:29.469317
+ Revised: 	2026/11/29 20:09:34.076033
*/

//! What a command may use besides its arguments and output streams: the environment, a way to ask the user, a
//! text editor and the settings screen.
//!
//! All are passed in, so tests can run every path, the first-run question and `--config edit` included, without
//! touching the real environment, a terminal or an editor.

use std::io;
use std::path::{Path, PathBuf};

use crate::cli::tui::SettingsScreen;
use crate::model::update::target;
use crate::platform::{self, install, install_record};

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

/// The program an update replaces.
pub trait Program {
    /// Puts the file `new`, which is release `version`, in place of the program; on failure, where the program is
    /// and why.
    fn replace_with(&mut self, new: &Path, version: &str) -> Result<Replaced, (PathBuf, io::Error)>;
}

/// A program that was replaced, with anything left over to report.
#[derive(Debug, Default)]
pub struct Replaced {
    pub notes: Vec<String>,
}

/// The running program itself. Its path is read before anything moves; on Windows its old copy is deleted once it
/// exits, since a running program can't be, and the installed-app record of an installed copy gets the new version.
pub struct ThisProgram;

impl Program for ThisProgram {
    fn replace_with(&mut self, new: &Path, version: &str) -> Result<Replaced, (PathBuf, io::Error)> {
        let exe = install::current_exe().map_err(|error| (PathBuf::from("metadata"), error))?;
        let old = install::swap_in(new, &exe).map_err(|error| (exe.clone(), error))?;
        let mut notes = Vec::new();
        if let Err(error) = install::remove_running_old(&old) {
            notes.push(format!("note: the old copy {} couldn't be removed: {error}", old.display()));
        }
        let record = install_record::record_key(target::WINDOWS_APP_ID);
        if let Err(error) = install_record::correct_version(&record, &exe, version) {
            notes.push(format!("note: the installed-app list still shows the old version: {error}"));
        }
        Ok(Replaced { notes })
    }
}

/// Whether the daily update check may run alongside a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomaticCheck {
    /// Someone is at the terminal.
    InTerminal,
    /// A hook, a pipe or a script: never.
    Off,
}

/// The environment variables, the prompt, the editor and the program a command runs with.
pub struct Context<'a> {
    /// Reads an environment variable.
    pub var: &'a dyn Fn(&str) -> Option<String>,
    pub prompt: &'a mut dyn Prompt,
    pub editor: &'a mut dyn Editor,
    pub screen: &'a mut dyn SettingsScreen,
    pub program: &'a mut dyn Program,
    pub automatic_check: AutomaticCheck,
}
