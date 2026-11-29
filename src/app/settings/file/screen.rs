/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:10.965090
+ Revised: 	2026/11/29 20:09:34.433285
*/

//! `--config edit` on the settings screen.
//!
//! Each save rewrites only the lines of the settings that changed, so comments and other lines stay, and replaces
//! the file all at once. A file changed by someone else while the screen is open is never overwritten: that save is
//! refused with a message on the screen. On a release build the screen also shows where this copy stands, and Enter
//! on that row checks for a new release.

use std::path::Path;

use super::summary;
use crate::app::settings::{AUTHOR_VARIABLE, Var, read_settings};
use crate::app::update::{self, Build, Setup};
use crate::app::{Context, Failure, Outcome};
use crate::cli::about;
use crate::cli::form::{About, Form};
use crate::cli::tui::Actions;
use crate::model::author;
use crate::model::config::{self, Settings};
use crate::platform;

/// Shows `settings` (read from `current`, the text at `path`) on the screen, saving whenever the user asks; prints
/// the settings afterwards if anything was saved.
pub(super) fn edit_on_screen(
    context: &mut Context<'_>,
    path: &Path,
    current: Option<String>,
    settings: Settings,
) -> Result<Outcome, Failure> {
    let var = context.var;
    let build = update::build(var);
    let mut form = Form::new(settings.clone(), about(var, path, current.as_deref(), &build));
    if let Ok(Build::Release(_)) = &build {
        form = form.with_updates("not checked yet: Enter to look now".to_owned());
    }
    let setup = match build {
        Ok(Build::Release(setup)) => Some(setup),
        _ => None,
    };
    let mut actions = ScreenActions { path, on_disk: Saved { text: current, settings, changed: false }, setup };
    context.screen.edit(form, &mut actions).map_err(Failure::Screen)?;
    if !actions.on_disk.changed {
        return Ok(Outcome::Unchanged(format!("nothing was changed in {}", path.display())));
    }
    Ok(Outcome::Shown(summary(var, path, actions.on_disk.text.as_deref())?))
}

/// Saves to the settings file at `path`, and checks for updates on a release build.
struct ScreenActions<'a> {
    path: &'a Path,
    on_disk: Saved,
    setup: Option<Setup>,
}

impl Actions for ScreenActions<'_> {
    fn save(&mut self, settings: &Settings) -> Result<(), String> {
        self.on_disk.save(self.path, settings).map_err(|failure| failure.to_string())
    }

    fn check_updates(&mut self, settings: &Settings) -> String {
        let Some(setup) = &self.setup else { return update::SOURCE_BUILD.to_owned() };
        let status = update::check(setup, settings.skipped_version.as_deref());
        update::status_line(&status, &platform::local_time_of_day(platform::now_seconds()))
    }
}

/// The settings file as this screen last read or wrote it.
struct Saved {
    text: Option<String>,
    settings: Settings,
    /// Whether this screen wrote it.
    changed: bool,
}

impl Saved {
    /// Writes `new` over the settings at `path`, unless the file changed since it was read here.
    fn save(&mut self, path: &Path, new: &Settings) -> Result<(), Failure> {
        if read_settings(path)? != self.text {
            return Err(Failure::ChangedMeanwhile(path.to_owned()));
        }
        let text = config::with_changes(self.text.as_deref().unwrap_or_default(), &self.settings, new);
        platform::replace_creating_folder(path, &text).map_err(|error| Failure::Write(path.to_owned(), error))?;
        *self = Self { text: Some(text), settings: new.clone(), changed: true };
        Ok(())
    }
}

/// The path, the notes shown under the rows (a file not made yet, `METADATA_AUTHOR` overriding the author, the file's
/// lines that set nothing) and the About section, which says which build this is.
fn about(var: Var<'_>, path: &Path, text: Option<&str>, build: &Result<Build, update::UpdateError>) -> About {
    let mut notes = Vec::new();
    if text.is_none() {
        notes.push("The file doesn't exist yet; saving creates it.".to_owned());
    }
    if let Some(overriding) = author::given(var(AUTHOR_VARIABLE).as_deref()) {
        notes.push(format!("{AUTHOR_VARIABLE} is set, so new headers name {overriding} whatever the author here."));
    }
    notes.extend(config::ignored(text.unwrap_or_default()).iter().map(ToString::to_string));
    About { path: path.display().to_string(), notes, program: about::lines(&update::build_line(build)) }
}
