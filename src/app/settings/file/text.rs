// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:50:10.990128
//+ Revised: 	2026/11/28 21:50:10.990128
// -----------------------------------------------------------------------------

//! `--config edit` in a text editor.
//!
//! The editor gets a copy beside the file (`config.edit.toml`), not the file itself. The copy replaces the file only
//! when the editor closes on settings that read correctly, all at once, so a typo never breaks the next `-c`. A copy
//! that doesn't read correctly is offered again with the error; declining leaves the settings as they were.

use std::io;
use std::path::Path;

use super::summary;
use crate::app::settings::read_settings;
use crate::app::{Context, Failure, Outcome};
use crate::model::config::{self, BadLine};
use crate::platform;

/// Opens a copy of the settings `current` at `path` (every key, commented out, when there are none yet) in the
/// editor, then saves it over the settings if it reads correctly.
pub(super) fn edit_as_text(context: &mut Context<'_>, path: &Path, current: Option<&str>) -> Result<Outcome, Failure> {
    let draft = path.with_extension("edit.toml");
    let start = current.unwrap_or(config::TEMPLATE);
    platform::create_new(&draft, start).map_err(|error| Failure::Draft(draft.clone(), error))?;
    let edited = edit_until_valid(context, path, &draft);
    let removed = platform::remove_if_present(&draft).map_err(|error| Failure::Cleanup(draft.clone(), error));
    let edited = edited?;
    removed?;
    if edited == start {
        return Ok(Outcome::Unchanged(format!("nothing was changed in {}", path.display())));
    }
    platform::replace_creating_folder(path, &edited).map_err(|error| Failure::Write(path.to_owned(), error))?;
    Ok(Outcome::Shown(summary(context.var, path, Some(&edited))?))
}

/// Opens `draft` in the editor until it closes on settings that read correctly, and returns them; the user may give
/// up after an error instead.
fn edit_until_valid(context: &mut Context<'_>, path: &Path, draft: &Path) -> Result<String, Failure> {
    let command = platform::editor_command(context.var, platform::FAMILY);
    loop {
        context.editor.edit(&command, draft).map_err(|error| Failure::Editor(command.clone(), error))?;
        let gone = || Failure::Read(draft.to_owned(), io::Error::from(io::ErrorKind::NotFound));
        let text = read_settings(draft)?.ok_or_else(gone)?;
        match config::parse(&text) {
            Ok(_) => return Ok(text),
            Err(bad) if edit_again(context, path, &bad)? => {}
            Err(bad) => return Err(Failure::Abandoned(path.to_owned(), bad)),
        }
    }
}

/// Whether the user wants to fix `bad` in the editor; yes unless they answer no, and no when nobody can answer.
fn edit_again(context: &mut Context<'_>, path: &Path, bad: &BadLine) -> Result<bool, Failure> {
    let question = format!("error: {}: {bad}\nEdit again? [Y/n] ", path.display());
    let answer = context.prompt.ask(&question).map_err(Failure::Ask)?;
    Ok(answer.is_some_and(|answer| !matches!(answer.trim().to_lowercase().as_str(), "n" | "no")))
}
