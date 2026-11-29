// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:23:10.582489
//+ Revised: 	2026/11/28 21:23:10.582489
// -----------------------------------------------------------------------------

//! Opening a file in the user's text editor and waiting for it to close.
//!
//! The editor is a command line, as git reads `GIT_EDITOR`: it may carry its own arguments (`code --wait`), so it
//! runs through the shell (`cmd` on Windows, `sh` elsewhere) with the file's path added at the end.

use std::io;
use std::path::Path;
use std::process::Command;

use super::Family;

/// The editor's command line: `VISUAL`, else `EDITOR`, else Notepad on Windows and `vi` elsewhere. Blank values
/// count as unset. `var` reads an environment variable (a parameter so tests can choose them).
pub fn editor_command(var: impl Fn(&str) -> Option<String>, family: Family) -> String {
    let set = |key: &str| var(key).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty());
    set("VISUAL").or_else(|| set("EDITOR")).unwrap_or_else(|| {
        match family {
            Family::Windows => "notepad",
            Family::Unix => "vi",
        }
        .to_owned()
    })
}

/// Runs `command` on `file` with this terminal's input and output, and waits for it to end. An editor that can't be
/// started, or that ends with a failure, is an error.
pub fn run_editor(command: &str, file: &Path) -> io::Result<()> {
    let status = shell(command, file).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("it ended with {status}"))) }
}

/// `cmd /D /S /C ""<command>" "<file>""`: with `/S` cmd takes off only the outer quotes, so a quoted editor path
/// keeps its own; `/D` skips the user's AutoRun commands.
#[cfg(windows)]
fn shell(command: &str, file: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    let mut shell = Command::new("cmd");
    shell.raw_arg(format!("/D /S /C \"{command} \"{}\"\"", file.display()));
    shell
}

/// `sh -c '<command> "$@"' sh <file>`: the path is an argument, never part of the shell text, so no character in it
/// needs quoting.
#[cfg(not(windows))]
fn shell(command: &str, file: &Path) -> Command {
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(format!("{command} \"$@\"")).arg("sh").arg(file);
    shell
}
