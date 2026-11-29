/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.965142
+ Revised: 	2026/11/29 20:09:35.138671
*/

//! `metadata --update`: checks, and installs a newer release after asking (or at once with `--yes`);
//! `--update check` only says where this copy stands, and `--update skip` stops the daily notice for the release on
//! offer until a newer one.

use std::io::Write;

use super::check::{self, Build, Setup};
use super::download::{self, LEFTOVER_AGE, PREFIX};
use super::messages::{SOURCE_BUILD, UpdateError, status_line};
use crate::app::{Context, Failure, Outcome, settings};
use crate::cli::{Confirm, UpdateAction};
use crate::model::update::check::{Offer, Status};
use crate::model::update::target::APP;
use crate::platform::{self, install};

/// Runs `action`; download progress goes to `err`.
pub(in crate::app) fn update(
    context: &mut Context<'_>,
    action: UpdateAction,
    err: &mut dyn Write,
) -> Result<Outcome, Failure> {
    let Build::Release(setup) = check::build(context.var).map_err(Failure::Update)? else {
        return match action {
            UpdateAction::Check => Ok(Outcome::Shown(vec![SOURCE_BUILD.to_owned()])),
            _ => Err(Failure::Update(UpdateError::SourceBuild)),
        };
    };
    for (file, error) in install::remove_old_files(&setup.dir.join("updates"), PREFIX, LEFTOVER_AGE) {
        // an old download that won't go is no reason to stop this one; it is tried again next time
        let _ = writeln!(err, "note: cannot remove the old download {}: {error}", file.display());
    }
    let skipped = settings::skipped_version(context)?;
    let status = check::check(&setup, skipped.as_deref());
    let line = status_line(&status, &platform::local_time_of_day(platform::now_seconds()));
    match (action, status) {
        (_, Status::Failed(reasons)) => Err(Failure::Update(UpdateError::Check(reasons))),
        (UpdateAction::Check, _) => Ok(Outcome::Shown(vec![line])),
        (UpdateAction::Skip, Status::Available(offer)) => skip(context, &offer),
        (UpdateAction::Skip, _) => Ok(Outcome::Unchanged(format!("there is no release to skip: {line}"))),
        (UpdateAction::Install(confirm), Status::Available(offer)) => {
            install(context, &Chosen { setup: &setup, offer: &offer }, confirm, err)
        }
        (UpdateAction::Install(_), _) => Ok(Outcome::Shown(vec![line])),
    }
}

/// Saves the offered version as skipped.
fn skip(context: &Context<'_>, offer: &Offer) -> Result<Outcome, Failure> {
    let version = offer.release.version.to_string();
    let path = settings::set_skipped_version(context, &version)?;
    Ok(Outcome::Shown(vec![format!(
        "{APP} {version} won't be offered again; a newer release will be  (saved in {})",
        path.display()
    )]))
}

/// The release to install, and how to reach it.
struct Chosen<'a> {
    setup: &'a Setup,
    offer: &'a Offer,
}

/// Asks unless `--yes` was given, then downloads, checks and puts the new program in place.
fn install(
    context: &mut Context<'_>,
    chosen: &Chosen<'_>,
    confirm: Confirm,
    err: &mut dyn Write,
) -> Result<Outcome, Failure> {
    let Chosen { setup, offer } = *chosen;
    let version = offer.release.version.to_string();
    if confirm == Confirm::Ask && !agrees(context, &version)? {
        return Ok(Outcome::Unchanged(format!("{APP} {version} wasn't installed")));
    }
    let mut percent = None;
    let mut progress = |received: u64, length: Option<u64>| {
        let now = length.filter(|length| *length > 0).map(|length| received * 100 / length);
        if now != percent && now.is_some() {
            percent = now;
            let _ = write!(err, "\rDownloading {APP} {version}… {} %", now.unwrap_or_default());
        }
    };
    let downloaded = download::fetch(setup, offer, &mut progress);
    let _ = writeln!(err);
    let file = downloaded.map_err(Failure::Update)?;
    let replaced = context.program.replace_with(&file, &version);
    let removed = install::remove_file(&file);
    let replaced = replaced.map_err(|(at, error)| {
        Failure::Update(UpdateError::Replace { at, why: error.to_string(), page: offer.release.page.clone() })
    })?;
    let mut lines = vec![format!("{APP} {version} is installed.")];
    lines.extend(replaced.notes);
    if let Err(error) = removed {
        lines.push(format!("note: the download {} couldn't be removed: {error}", file.display()));
    }
    Ok(Outcome::Shown(lines))
}

/// Whether the user says yes; nobody to ask (a hook, a pipe) is an error pointing at `--yes`.
fn agrees(context: &mut Context<'_>, version: &str) -> Result<bool, Failure> {
    let question = format!("Update {APP} to {version}? [y/N] ");
    let answer =
        context.prompt.ask(&question).map_err(Failure::Ask)?.ok_or(Failure::Update(UpdateError::NobodyToAsk))?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}
