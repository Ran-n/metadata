/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 18:50:40.986679
+ Revised: 	2026/11/29 20:09:34.263502
*/

//! The author of new headers: found for `-c` (asked for on first use), set by `--set-author` and
//! `--repo-git-identity`, shown by `--author`. The whole settings file is shown and edited in `file`.

use std::path::{Path, PathBuf};

use super::{Context, Failure, Outcome};
use crate::model::author::{self, Origin, Sources};
use crate::model::config::{self, Switch};
use crate::model::gitconfig;
use crate::platform;

mod file;

pub(super) use file::{edit_config, show_config};

/// The environment variable that names the author of new headers, ahead of everything else.
pub const AUTHOR_VARIABLE: &str = "METADATA_AUTHOR";

/// Reads an environment variable.
type Var<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The author for a new header in `file`. The settings file is read only when `METADATA_AUTHOR` is unset, and the
/// repository's config only when the settings turn that on. When nothing names anyone, the user is asked once and
/// the answer saved, so later runs don't ask again.
pub(super) fn find_author(context: &mut Context<'_>, file: &Path) -> Result<String, Failure> {
    match resolve(context.var, file) {
        Err(Failure::NoAuthor) => ask_author(context),
        found => found.map(|(author, _)| author),
    }
}

/// `--author [file]`: the author a new header in `file` (or in the current folder) gets, and where it comes from.
pub(super) fn show_author(context: &Context<'_>, file: Option<&Path>) -> Result<Outcome, Failure> {
    let (author, origin) = resolve(context.var, file.unwrap_or(Path::new(".")))?;
    let from = match origin {
        Origin::Variable => AUTHOR_VARIABLE.to_owned(),
        Origin::Repository => "the repository's git config".to_owned(),
        Origin::Settings => settings_path(context.var)?.display().to_string(),
    };
    Ok(Outcome::Shown(vec![format!("{author}  (from {from})")]))
}

/// `--set-author`: writes `author` to the settings file, keeping its other lines.
pub(super) fn set_author(context: &Context<'_>, author: &str) -> Result<Outcome, Failure> {
    let author = author::given(Some(author)).ok_or(Failure::BlankAuthor)?;
    let path = save(context.var, |text| config::with_author(text, &author))?;
    Ok(Outcome::Shown(vec![format!("new headers will name {author}  (saved in {})", path.display())]))
}

/// `--repo-git-identity on|off`: whether a repository's own git name and email come before the saved author.
pub(super) fn set_repo_git_identity(context: &Context<'_>, switch: Switch) -> Result<Outcome, Failure> {
    let path = save(context.var, |text| config::with_repo_git_identity(text, switch))?;
    let what = if switch == Switch::On {
        "the repository's own git name and email, where it has them, else the saved author"
    } else {
        "the saved author, whatever the repository's git identity"
    };
    Ok(Outcome::Shown(vec![format!("new headers will name {what}  (saved in {})", path.display())]))
}

/// Every setting, read from the settings file (the defaults when there is none yet).
pub(super) fn read_parsed(context: &Context<'_>) -> Result<config::Settings, Failure> {
    let path = settings_path(context.var)?;
    let text = read_settings(&path)?.unwrap_or_default();
    config::parse(&text).map_err(|bad| Failure::BadSettings(path, bad))
}

/// The version the user chose to skip.
pub(super) fn skipped_version(context: &Context<'_>) -> Result<Option<String>, Failure> {
    read_parsed(context).map(|settings| settings.skipped_version)
}

/// Saves `version` as the skipped one and returns the settings file's path.
pub(super) fn set_skipped_version(context: &Context<'_>, version: &str) -> Result<PathBuf, Failure> {
    save(context.var, |text| config::with_skipped_version(text, Some(version)))
}

/// The first-run question; a blank answer or none (no terminal) leaves the author unset.
fn ask_author(context: &mut Context<'_>) -> Result<String, Failure> {
    let path = settings_path(context.var)?;
    let question = format!(
        "No author is set for new headers yet. It will be saved in {}\n\
         (change it later with metadata --set-author).\nAuthor (Name <email>): ",
        path.display()
    );
    let answer = context.prompt.ask(&question).map_err(Failure::Ask)?;
    let author = author::given(answer.as_deref()).ok_or(Failure::NoAuthor)?;
    save(context.var, |text| config::with_author(text, &author))?;
    Ok(author)
}

/// Rewrites the settings file with `edit`, all at once, and returns its path.
fn save(var: Var<'_>, edit: impl Fn(&str) -> String) -> Result<PathBuf, Failure> {
    let path = settings_path(var)?;
    let current = read_settings(&path)?.unwrap_or_default();
    platform::replace_creating_folder(&path, &edit(&current)).map_err(|error| Failure::Write(path.clone(), error))?;
    Ok(path)
}

fn resolve(var: Var<'_>, file: &Path) -> Result<(String, Origin), Failure> {
    let mut sources = Sources { variable: var(AUTHOR_VARIABLE), ..Sources::default() };
    if author::resolve(&sources).is_none() {
        let path = settings_path(var)?;
        let text = read_settings(&path)?.unwrap_or_default();
        sources.settings = config::author(&text).map_err(|bad| Failure::BadSettings(path.clone(), bad))?;
        if config::repo_git_identity(&text).map_err(|bad| Failure::BadSettings(path, bad))? == Switch::On {
            sources.repository = repository_author(file)?;
        }
    }
    author::resolve(&sources).ok_or(Failure::NoAuthor)
}

/// The git identity of the repository holding `file`; `None` outside a repository or without a `user.name` there.
fn repository_author(file: &Path) -> Result<Option<String>, Failure> {
    let configs = platform::repo_configs(file).map_err(Failure::Repository)?;
    // the main repository's config first, then the worktree's own: the last value wins, as in git
    Ok(gitconfig::identity(&configs.join("\n")).author())
}

fn settings_path(var: Var<'_>) -> Result<PathBuf, Failure> {
    platform::config_path(var, platform::FAMILY).ok_or(Failure::NoSettingsFolder)
}

/// The settings file's text, or `None` when it doesn't exist yet.
fn read_settings(path: &Path) -> Result<Option<String>, Failure> {
    let bytes = platform::read_if_present(path).map_err(|error| Failure::Read(path.to_owned(), error))?;
    bytes.map(|bytes| String::from_utf8(bytes).map_err(|_| Failure::NotText(path.to_owned()))).transpose()
}
