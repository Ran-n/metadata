/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:11.019884
+ Revised: 	2026/11/29 20:09:34.165843
*/

//! Why a command failed, as the message the user reads after `error:`.

use std::fmt;
use std::io;
use std::path::PathBuf;

use super::AUTHOR_VARIABLE;
use super::update::UpdateError;
use crate::model::config::BadLine;

/// Why a command failed.
#[derive(Debug)]
pub(super) enum Failure {
    Read(PathBuf, io::Error),
    NotText(PathBuf),
    Write(PathBuf, io::Error),
    NoRevised(PathBuf),
    /// The file's format, such as JSON, has no comments to hold a header.
    NoComments(PathBuf),
    NoAuthor,
    BlankAuthor,
    NoSettingsFolder,
    BadSettings(PathBuf, BadLine),
    Ask(io::Error),
    Repository(io::Error),
    /// The copy `--config edit` opens couldn't be made.
    Draft(PathBuf, io::Error),
    /// The editor (this command line) couldn't start or failed.
    Editor(String, io::Error),
    /// The edited settings had this bad line and the user chose not to fix it.
    Abandoned(PathBuf, BadLine),
    /// The settings screen couldn't run.
    Screen(io::Error),
    /// The settings file changed after the screen read it.
    ChangedMeanwhile(PathBuf),
    /// The settings were handled, but the copy that was edited couldn't be removed.
    Cleanup(PathBuf, io::Error),
    /// Checking for or installing an update failed.
    Update(UpdateError),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(file, error) => write!(f, "cannot read {}: {error}", file.display()),
            Self::NotText(file) => write!(f, "{} is not UTF-8 text; it was left unchanged", file.display()),
            Self::Write(file, error) => write!(f, "cannot write {}: {error}", file.display()),
            Self::NoRevised(file) => {
                write!(f, "{} has no header with a Revised line; add one with -c", file.display())
            }
            Self::NoComments(file) => write!(f, "{} can't hold a header: its format has no comments", file.display()),
            Self::NoAuthor => write!(
                f,
                "no author for new headers: run metadata --set-author \"Name <email>\" (or set {AUTHOR_VARIABLE})"
            ),
            Self::BlankAuthor => write!(f, "the author can't be blank"),
            Self::NoSettingsFolder => {
                write!(f, "cannot tell where the settings file goes: set METADATA_CONFIG to its path")
            }
            Self::BadSettings(path, bad) => write!(f, "{}: {bad}", path.display()),
            Self::Ask(error) => write!(f, "cannot ask: {error}"),
            Self::Repository(error) => write!(f, "cannot read the repository's git config: {error}"),
            Self::Draft(draft, error) if error.kind() == io::ErrorKind::AlreadyExists => write!(
                f,
                "the settings are already being edited in {}; delete it if no editor has it open",
                draft.display()
            ),
            Self::Draft(draft, error) => write!(f, "cannot make {} to edit: {error}", draft.display()),
            Self::Editor(command, error) => {
                write!(f, "the editor `{command}` failed: {error}; the settings were left as they were")
            }
            Self::Abandoned(path, bad) => {
                write!(f, "{} was left as it was: in the edited copy, {bad}", path.display())
            }
            Self::Screen(error) => write!(f, "cannot show the settings screen: {error}"),
            Self::ChangedMeanwhile(path) => write!(
                f,
                "{} was changed by something else while open here, so it wasn't overwritten; quit and open it again",
                path.display()
            ),
            Self::Cleanup(draft, error) => write!(f, "cannot remove {}: {error}", draft.display()),
            Self::Update(error) => write!(f, "{error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_cannot_be_removed_is_named() {
        let failure = Failure::Cleanup(PathBuf::from("config.edit.toml"), io::Error::other("in use"));
        assert_eq!(failure.to_string(), "cannot remove config.edit.toml: in use");
    }

    #[test]
    fn a_file_changed_meanwhile_says_so_and_how_to_go_on() {
        let failure = Failure::ChangedMeanwhile(PathBuf::from("config.toml"));
        let message = failure.to_string();
        assert!(message.starts_with("config.toml was changed by something else while open here"), "{message}");
        assert!(message.ends_with("quit and open it again"), "{message}");
    }
}
