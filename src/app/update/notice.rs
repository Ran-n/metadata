/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.032981
+ Revised: 	2026/11/29 20:09:35.686331
*/

//! The daily check, run alongside another command.
//!
//! It runs only when someone is at the terminal (never in a hook, a pipe or a script), when `check_automatically`
//! is on, in a release build, and when a check is due. It runs on its own thread while the command works, and once
//! the command is done it gets at most 2 seconds more; a check still running then is abandoned, since it only reads.
//! When a newer release is on offer, one line on stderr says so.

use std::io::Write;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::check::{self, Build};
use crate::app::{AutomaticCheck, Context, settings};
use crate::model::config::Switch;
use crate::model::update::check::Status;
use crate::model::update::schedule::{self, Checked};
use crate::model::update::target::APP;
use crate::platform;

/// How long a finished command waits for the check.
const GRACE: Duration = Duration::from_secs(2);

/// A check running alongside the command.
pub(in crate::app) struct Pending {
    result: Receiver<Status>,
}

/// Starts the daily check when it is due; `None` when it isn't, or can't run here.
pub(in crate::app) fn start(context: &Context<'_>) -> Option<Pending> {
    if context.automatic_check != AutomaticCheck::InTerminal {
        return None;
    }
    // settings that don't read are reported by the commands that use them; the notice just stays quiet
    let settings = settings::read_parsed(context).ok()?;
    if settings.check_automatically == Switch::Off {
        return None;
    }
    let Ok(Build::Release(setup)) = check::build(context.var) else { return None };
    let now = platform::now_seconds();
    if !schedule::is_due(check::checked(&setup.dir), now) {
        return None;
    }
    // an attempt that can't be recorded is tried again on the next run instead of in an hour
    drop(check::record(&setup.dir, |checked| Checked { attempt: Some(now), ..checked }));
    let (sender, result) = mpsc::channel();
    let skipped = settings.skipped_version;
    let worker = move || drop(sender.send(check::check(&setup, skipped.as_deref())));
    thread::Builder::new().name(format!("{APP}-update")).spawn(worker).ok()?;
    Some(Pending { result })
}

/// Once the command is done: waits briefly for the check and, when a newer release is on offer, says so on `err`.
pub(in crate::app) fn finish(pending: Option<Pending>, finished: Instant, err: &mut dyn Write) {
    let Some(pending) = pending else { return };
    let left = GRACE.saturating_sub(finished.elapsed());
    if let Ok(Status::Available(offer)) = pending.result.recv_timeout(left) {
        let version = offer.release.version;
        // a closed stderr has nobody to tell
        let _ = writeln!(err, "note: {APP} {version} is available: run {APP} --update (or {APP} --update skip)");
    }
}
