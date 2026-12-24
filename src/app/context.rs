/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 18:55:29.469317
+ Revised: 	2026/12/24 19:29:55.435318
*/

//! What a command may use besides its arguments and output streams: the environment, a way to ask the user, a
//! text editor and the settings screen.
//!
//! All are passed in, so tests can run every path, the first-run question and `--config edit` included, without
//! touching the real environment, a terminal or an editor.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use semver::Version;

use super::update::{self, Build, System, Trust};
use crate::cli::tui::SettingsScreen;
use crate::model::update::signature::hashes;
use crate::model::update::target;
use crate::platform::install_record::Users;
use crate::platform::{self, elevate, install, install_record};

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
    /// Puts `new` in place of the program; on failure, where the program is and why.
    fn replace_with(&mut self, new: &Download) -> Result<Replaced, (PathBuf, io::Error)>;
}

/// A downloaded release whose checksum and signature hold.
#[derive(Debug, Clone)]
pub struct Download {
    pub path: PathBuf,
    pub version: String,
    /// Its BLAKE3 hash, in lowercase hex.
    pub blake3: String,
    /// The text of its `.minisig` file, for the administrator's run, which checks it again.
    pub signature: String,
}

impl Download {
    /// Whether `copy` still holds the bytes that were checked.
    pub fn check(&self, copy: &Path) -> io::Result<()> {
        if hashes::of(&platform::read(copy)?).blake3 == self.blake3 {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::InvalidData, "the download changed after it was checked"))
        }
    }
}

/// A program that was replaced, with anything left over to report.
#[derive(Debug, Default)]
pub struct Replaced {
    pub notes: Vec<String>,
}

/// The running program itself. Its path is read before anything moves; on Windows its old copy is deleted once it
/// exits, since a running program can't be, and the installed-app record of an installed copy gets the new version. In a
/// folder only an administrator may write, a run of the program with administrator rights does it (see
/// `update::administrator`).
pub struct ThisProgram;

impl Program for ThisProgram {
    fn replace_with(&mut self, new: &Download) -> Result<Replaced, (PathBuf, io::Error)> {
        let exe = install::current_exe().map_err(|error| (PathBuf::from("metadata"), error))?;
        let replaced = match install::probe_beside(&exe) {
            Err(error) if cfg!(windows) && error.kind() == io::ErrorKind::PermissionDenied => {
                update::replace_as_administrator(&exe, new, &elevate::run)
            }
            // any other trouble in that folder stops the swap too, which then says what it is
            _ => replace_directly(&exe, new),
        };
        replaced.map_err(|error| (exe, error))
    }
}

/// Replaces `exe`, in a folder this user may write.
fn replace_directly(exe: &Path, new: &Download) -> io::Result<Replaced> {
    let old = install::swap_in(&new.path, exe, &|copy| new.check(copy))?;
    let mut notes = Vec::new();
    if let Err(error) = install::remove_running_old(&old) {
        notes.push(format!("note: the old copy {} couldn't be removed: {error}", old.display()));
    }
    for users in [Users::One, Users::All] {
        if let Err(error) = correct_record(users, exe, &new.version) {
            notes.push(format!("note: the installed-app list still shows the old version: {error}"));
        }
    }
    Ok(Replaced { notes })
}

fn correct_record(users: Users, exe: &Path, version: &str) -> io::Result<bool> {
    install_record::correct_version(users, &install_record::record_key(target::WINDOWS_APP_ID), exe, version)
}

/// Does the administrator's half of an update when `args` ask for it (`--replace-installed <download>`, which only the
/// updater passes) and returns its exit code; `None` for any other command line.
pub fn administrator_run(args: &[String], var: &dyn Fn(&str) -> Option<String>) -> Option<ExitCode> {
    if args.first().map(String::as_str) != Some(update::FLAG) {
        return None;
    }
    let (Some(download), Ok(Build::Release(setup)), Ok(exe), Ok(running)) =
        (args.get(1), update::build(var), install::current_exe(), Version::parse(target::VERSION))
    else {
        return Some(ExitCode::FAILURE);
    };
    let trust = Trust { keys: &setup.keys, running, target: setup.target };
    let system = System {
        record: &|exe, version| correct_record(Users::All, exe, version),
        delete_later: &elevate::delete_at_restart,
    };
    Some(ExitCode::from(update::helper(Path::new(download), &exe, &trust, &system)))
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
