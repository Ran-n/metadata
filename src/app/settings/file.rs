/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:23:10.606589
+ Revised: 	2026/11/29 20:09:34.348304
*/

//! The settings file as a whole: `--config` shows every setting and where it lives; `--config edit` opens them on the
//! settings screen (`screen`) or in the user's text editor (`text`).

use std::path::Path;

use super::{AUTHOR_VARIABLE, Var, read_settings, settings_path};
use crate::app::{Context, Failure, Outcome};
use crate::model::author;
use crate::model::config::{self, ConfigEditor, Switch};

mod screen;
mod text;

/// `--config`: the settings file's path, every setting's value and the lines that set nothing.
pub(in crate::app) fn show_config(context: &Context<'_>) -> Result<Outcome, Failure> {
    let path = settings_path(context.var)?;
    let text = read_settings(&path)?;
    Ok(Outcome::Shown(summary(context.var, &path, text.as_deref())?))
}

/// `--config edit [tui|text]`: the editor asked for, else the one the settings choose. Settings that don't read
/// correctly open in the text editor, the one place they can be fixed, unless the screen was asked for.
pub(in crate::app) fn edit_config(context: &mut Context<'_>, asked: Option<ConfigEditor>) -> Result<Outcome, Failure> {
    let path = settings_path(context.var)?;
    let current = read_settings(&path)?;
    let parsed = config::parse(current.as_deref().unwrap_or_default());
    match (asked, parsed) {
        (Some(ConfigEditor::Text), _) | (None, Err(_)) => text::edit_as_text(context, &path, current.as_deref()),
        (Some(ConfigEditor::Tui), Err(bad)) => Err(Failure::BadSettings(path, bad)),
        (None, Ok(settings)) if settings.config_editor == ConfigEditor::Text => {
            text::edit_as_text(context, &path, current.as_deref())
        }
        (_, Ok(settings)) => screen::edit_on_screen(context, &path, current, settings),
    }
}

/// The lines `--config` prints for the settings `text` at `path` (`None` when there is no file yet).
pub(super) fn summary(var: Var<'_>, path: &Path, text: Option<&str>) -> Result<Vec<String>, Failure> {
    let settings = config::parse(text.unwrap_or_default()).map_err(|bad| Failure::BadSettings(path.into(), bad))?;
    let mut lines = vec![match text {
        Some(_) => path.display().to_string(),
        None => format!("{}  (not created yet)", path.display()),
    }];
    let author = settings.author.as_deref().unwrap_or("not set: the first -c asks for it");
    lines.push(format!("  author               {author}"));
    if let Some(overriding) = author::given(var(AUTHOR_VARIABLE).as_deref()) {
        lines.push(format!("                       ({AUTHOR_VARIABLE} overrides it with {overriding})"));
    }
    let on = |switch| if switch == Switch::On { "true" } else { "false" };
    lines.push(format!("  repo_git_identity    {}", on(settings.repo_git_identity)));
    lines.push(format!("  config_editor        {}", settings.config_editor.name()));
    lines.push(format!("  check_automatically  {}", on(settings.check_automatically)));
    lines.push(format!("  skipped_version      {}", settings.skipped_version.as_deref().unwrap_or("none")));
    lines.extend(config::ignored(text.unwrap_or_default()).iter().map(|ignored| format!("  {ignored}")));
    Ok(lines)
}
