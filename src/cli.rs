/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:16.939520
+ Revised: 	2026/11/29 20:09:36.301183
*/

//! The command line: which flags exist, what they mean and the help text; and the settings screen (`form` is its
//! state, `tui` draws it).

use std::fmt;
use std::path::PathBuf;

use crate::model::config::{ConfigEditor, Switch};

pub mod about;
mod file_types;
pub mod form;
pub mod tui;

const USAGE: &str = "\
Usage: metadata <flag> <file>

  -v <file>   view the header
  -m <file>   update the Revised date
  -c <file>   create a header
  -d <file>   delete the header
  -h          show this help (also ?, -? and --help)
  -V          show the version (also --version)
  --about     who made metadata, its license and where to find more

  --set-author \"Name <email>\"   save the author new headers name
  --repo-git-identity on|off     name a repository's own git user.name and user.email instead, where set
  --author [file]                show the author a new header (in file) gets, and where it comes from
  --config                       show every setting and the file that holds them
  --config edit [tui|text]       edit the settings on a screen here (tui) or in $VISUAL or $EDITOR (text: Notepad
                                 on Windows, vi elsewhere); without tui or text, the config_editor setting picks
  --update [--yes]               install a newer release, after asking (--yes: without asking)
  --update check                 say whether a newer release is out
  --update skip                  stop the daily notice about the newest release, until a newer one

The first -c asks for the author and saves it in %APPDATA%\\metadata\\config.toml on Windows and
~/.config/metadata/config.toml elsewhere (METADATA_CONFIG names another file); METADATA_AUTHOR overrides it.
Run in a terminal, metadata looks for a newer release once a day (check_automatically = false turns it off).
";

/// The help text, printed for `-h` and after a usage error: the flags, then the file types.
pub fn help() -> String {
    format!("{USAGE}\nFile types, by how the header is written:\n{}", file_types::listing())
}

/// The version line, printed for `-V`: `metadata X.Y.Z`.
pub fn version() -> String {
    format!("metadata {}\n", env!("CARGO_PKG_VERSION"))
}

/// What to do to the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    View,
    Modify,
    Create,
    Delete,
}

/// What the user asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    About,
    Run(Action, PathBuf),
    SetAuthor(String),
    SetRepoGitIdentity(Switch),
    /// The author for a new header in this file, or in the current folder.
    ShowAuthor(Option<PathBuf>),
    ShowConfig,
    /// Edit the settings with this editor, or the one the settings choose.
    EditConfig(Option<ConfigEditor>),
    Update(UpdateAction),
}

/// What `--update` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    /// Install a newer release.
    Install(Confirm),
    /// Only say where this copy stands.
    Check,
    /// Stop offering the newest release.
    Skip,
}

/// Whether installing asks first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    Ask,
    /// `--yes`.
    Yes,
}

/// Why a command line couldn't be understood.
#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    UnknownFlag(String),
    MissingFile(String),
    MissingAuthor,
    NotOnOrOff(Option<String>),
    NotEdit(String),
    NotTuiOrText(String),
    NotUpdateAction(String),
    ExtraArgument(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFlag(flag) => write!(f, "unknown flag '{flag}'"),
            Self::MissingFile(flag) => write!(f, "'{flag}' needs a file"),
            Self::MissingAuthor => write!(f, "'--set-author' needs the author, such as \"Name <email>\""),
            Self::NotOnOrOff(Some(value)) => write!(f, "'--repo-git-identity' takes on or off, not '{value}'"),
            Self::NotOnOrOff(None) => write!(f, "'--repo-git-identity' takes on or off"),
            Self::NotEdit(value) => write!(f, "'--config' takes nothing or edit, not '{value}'"),
            Self::NotTuiOrText(value) => write!(f, "'--config edit' takes tui or text, not '{value}'"),
            Self::NotUpdateAction(value) => write!(f, "'--update' takes --yes, check or skip, not '{value}'"),
            Self::ExtraArgument(arg) => write!(f, "unexpected argument '{arg}'"),
        }
    }
}

/// Reads the arguments after the program name. No arguments at all means help.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, ParseError> {
    let mut args = args.into_iter();
    let Some(flag) = args.next() else { return Ok(Command::Help) };
    if matches!(flag.as_str(), "-h" | "?" | "-?" | "--help") {
        return no_more(args, Command::Help);
    }
    if matches!(flag.as_str(), "-V" | "--version") {
        return no_more(args, Command::Version);
    }
    if flag.starts_with("--") {
        return parse_setting(&flag, args);
    }
    let action = match flag.as_str() {
        "-v" => Action::View,
        "-m" => Action::Modify,
        "-c" => Action::Create,
        "-d" => Action::Delete,
        _ => return Err(ParseError::UnknownFlag(flag)),
    };
    let file = args.next().ok_or(ParseError::MissingFile(flag))?;
    no_more(args, Command::Run(action, PathBuf::from(file)))
}

/// The long flags, which read or change the settings.
fn parse_setting(flag: &str, mut args: impl Iterator<Item = String>) -> Result<Command, ParseError> {
    let command = match flag {
        "--about" => Command::About,
        "--author" => Command::ShowAuthor(args.next().map(PathBuf::from)),
        "--config" => parse_config(&mut args)?,
        "--update" => Command::Update(match args.next().as_deref() {
            None => UpdateAction::Install(Confirm::Ask),
            Some("--yes") => UpdateAction::Install(Confirm::Yes),
            Some("check") => UpdateAction::Check,
            Some("skip") => UpdateAction::Skip,
            Some(other) => return Err(ParseError::NotUpdateAction(other.to_owned())),
        }),
        "--set-author" => Command::SetAuthor(args.next().ok_or(ParseError::MissingAuthor)?),
        "--repo-git-identity" => match args.next().as_deref() {
            Some("on") => Command::SetRepoGitIdentity(Switch::On),
            Some("off") => Command::SetRepoGitIdentity(Switch::Off),
            other => return Err(ParseError::NotOnOrOff(other.map(str::to_owned))),
        },
        _ => return Err(ParseError::UnknownFlag(flag.to_owned())),
    };
    no_more(args, command)
}

/// `--config`, `--config edit` and `--config edit tui|text`.
fn parse_config(args: &mut impl Iterator<Item = String>) -> Result<Command, ParseError> {
    match args.next().as_deref() {
        None => return Ok(Command::ShowConfig),
        Some("edit") => {}
        Some(other) => return Err(ParseError::NotEdit(other.to_owned())),
    }
    let editor = match args.next().as_deref() {
        None => None,
        Some("tui") => Some(ConfigEditor::Tui),
        Some("text") => Some(ConfigEditor::Text),
        Some(other) => return Err(ParseError::NotTuiOrText(other.to_owned())),
    };
    Ok(Command::EditConfig(editor))
}

/// Accepts `command` only when nothing follows it.
fn no_more(mut rest: impl Iterator<Item = String>, command: Command) -> Result<Command, ParseError> {
    match rest.next() {
        Some(extra) => Err(ParseError::ExtraArgument(extra)),
        None => Ok(command),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Command, ParseError> {
        parse(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn no_arguments_means_help() {
        assert_eq!(parse_strs(&[]), Ok(Command::Help));
    }

    #[test]
    fn every_help_spelling_means_help() {
        for flag in ["-h", "?", "-?", "--help"] {
            assert_eq!(parse_strs(&[flag]), Ok(Command::Help), "{flag}");
        }
    }

    #[test]
    fn update_takes_yes_check_or_skip() {
        let cases = [
            (&["--update"][..], UpdateAction::Install(Confirm::Ask)),
            (&["--update", "--yes"][..], UpdateAction::Install(Confirm::Yes)),
            (&["--update", "check"][..], UpdateAction::Check),
            (&["--update", "skip"][..], UpdateAction::Skip),
        ];
        for (args, action) in cases {
            assert_eq!(parse_strs(args), Ok(Command::Update(action)), "{args:?}");
        }
        assert_eq!(parse_strs(&["--update", "now"]), Err(ParseError::NotUpdateAction("now".into())));
        assert_eq!(parse_strs(&["--update", "check", "x"]), Err(ParseError::ExtraArgument("x".into())));
        assert_eq!(
            ParseError::NotUpdateAction("now".into()).to_string(),
            "'--update' takes --yes, check or skip, not 'now'"
        );
    }

    #[test]
    fn about_takes_nothing_after_it() {
        assert_eq!(parse_strs(&["--about"]), Ok(Command::About));
        assert_eq!(parse_strs(&["--about", "x"]), Err(ParseError::ExtraArgument("x".into())));
    }

    #[test]
    fn both_version_spellings_mean_version() {
        for flag in ["-V", "--version"] {
            assert_eq!(parse_strs(&[flag]), Ok(Command::Version), "{flag}");
        }
        assert_eq!(parse_strs(&["-V", "x"]), Err(ParseError::ExtraArgument("x".into())));
    }

    #[test]
    fn the_version_line_names_the_program_and_the_manifest_version() {
        assert_eq!(version(), format!("metadata {}\n", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn each_flag_maps_to_its_command() {
        for (flag, action) in
            [("-v", Action::View), ("-m", Action::Modify), ("-c", Action::Create), ("-d", Action::Delete)]
        {
            assert_eq!(parse_strs(&[flag, "a.rs"]), Ok(Command::Run(action, PathBuf::from("a.rs"))), "{flag}");
        }
    }

    #[test]
    fn a_file_name_with_spaces_is_kept_whole() {
        assert_eq!(parse_strs(&["-v", "my file.sh"]), Ok(Command::Run(Action::View, PathBuf::from("my file.sh"))));
    }

    #[test]
    fn help_lists_every_known_file_type() {
        let help = help();
        let words: Vec<&str> = help.split_whitespace().collect();
        for extension in crate::model::filetype::KNOWN.iter().flat_map(|known| known.extensions) {
            assert!(words.contains(&format!(".{extension}").as_str()), "{extension}");
        }
        assert!(help.starts_with("Usage: metadata <flag> <file>"));
        assert!(help.lines().all(|line| line.chars().count() <= 118), "{help}");
        assert!(help.contains("\n  #             .sh .bash .zsh"), "{help}");
        assert!(help.contains("and any other file\n") && help.contains("  no comments   .json (refused)\n"));
    }

    #[test]
    fn unknown_flag_is_an_error() {
        assert_eq!(parse_strs(&["-x", "a.rs"]), Err(ParseError::UnknownFlag("-x".into())));
    }

    #[test]
    fn a_flag_without_a_file_is_an_error() {
        assert_eq!(parse_strs(&["-m"]), Err(ParseError::MissingFile("-m".into())));
    }

    #[test]
    fn extra_arguments_are_an_error() {
        assert_eq!(parse_strs(&["-v", "a.rs", "b.rs"]), Err(ParseError::ExtraArgument("b.rs".into())));
        assert_eq!(parse_strs(&["-h", "x"]), Err(ParseError::ExtraArgument("x".into())));
    }

    #[test]
    fn errors_read_as_sentences() {
        assert_eq!(ParseError::UnknownFlag("-x".into()).to_string(), "unknown flag '-x'");
        assert_eq!(ParseError::MissingFile("-m".into()).to_string(), "'-m' needs a file");
        assert_eq!(ParseError::ExtraArgument("b".into()).to_string(), "unexpected argument 'b'");
    }
}
