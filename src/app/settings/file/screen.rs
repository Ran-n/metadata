// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:50:10.965090
//+ Revised: 	2026/11/28 21:50:10.965090
// -----------------------------------------------------------------------------

//! `--config edit` on the settings screen.
//!
//! Each save rewrites only the lines of the settings that changed, so comments and other lines stay, and replaces
//! the file all at once. A file changed by someone else while the screen is open is never overwritten: that save is
//! refused with a message on the screen.

use std::path::Path;

use super::summary;
use crate::app::settings::{AUTHOR_VARIABLE, Var, read_settings};
use crate::app::{Context, Failure, Outcome};
use crate::cli::form::{About, Form};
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
    let form = Form::new(settings.clone(), about(var, path, current.as_deref()));
    let mut on_disk = Saved { text: current, settings, changed: false };
    let mut save = |new: &Settings| on_disk.save(path, new).map_err(|failure| failure.to_string());
    context.screen.edit(form, &mut save).map_err(Failure::Screen)?;
    if !on_disk.changed {
        return Ok(Outcome::Unchanged(format!("nothing was changed in {}", path.display())));
    }
    Ok(Outcome::Shown(summary(var, path, on_disk.text.as_deref())?))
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

/// The path and the notes shown under the rows: a file not made yet, `METADATA_AUTHOR` overriding the author, and the
/// file's lines that set nothing.
fn about(var: Var<'_>, path: &Path, text: Option<&str>) -> About {
    let mut notes = Vec::new();
    if text.is_none() {
        notes.push("The file doesn't exist yet; saving creates it.".to_owned());
    }
    if let Some(overriding) = author::given(var(AUTHOR_VARIABLE).as_deref()) {
        notes.push(format!("{AUTHOR_VARIABLE} is set, so new headers name {overriding} whatever the author here."));
    }
    notes.extend(config::ignored(text.unwrap_or_default()).iter().map(ToString::to_string));
    About { path: path.display().to_string(), notes }
}
