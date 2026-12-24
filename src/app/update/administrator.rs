/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 19:29:51.385742
+ Revised: 	2026/12/24 19:29:51.385742
*/

//! Updating a copy in a folder only an administrator may write, such as the all-users one in `C:\Program Files`: this
//! program runs itself again with administrator rights as `metadata --replace-installed <download>`, a flag the help
//! leaves out because only the updater uses it.
//!
//! [`replace`] is this user's half: it leaves the signature beside the download, runs the other half and reads how it
//! ended. [`helper`] is the administrator's half, and trusts nothing it is given. It replaces its own program, and
//! only with a file whose signature, by a release key, names this system's portable program in a newer version; the
//! copy beside the program is what gets checked, so nobody can change it in between. It answers by exit code, with
//! the reason in `<download>.reason`.

use std::io;
use std::path::{Path, PathBuf};

use semver::Version;

use super::download::PREFIX;
use crate::app::context::{Download, Replaced};
use crate::model::update::signature::minisign::{self, Signature, Statement};
use crate::model::update::signature::{PublicKey, hashes};
use crate::model::update::target::asset_name;
use crate::platform::{self, elevate, install, vetted};

/// The flag of the administrator's run.
pub(in crate::app) const FLAG: &str = "--replace-installed";
/// How the administrator's run ends. 2 is left out: it is the exit code of a wrong command line.
const DONE: u8 = 0;
const FAILED: u8 = 1;
/// The program was replaced, with something the user should know.
const DONE_WITH_NOTE: u8 = 3;
/// A signature is about 350 bytes, and a reason one line.
const TEXT_LIMIT: u64 = 1024;

/// Starts a program with these arguments as an administrator and returns its exit code.
pub(in crate::app) type Run<'a> = &'a dyn Fn(&Path, &[String]) -> io::Result<u32>;

/// Replaces `exe` with `new` through an administrator's run of `exe`.
pub(in crate::app) fn replace(exe: &Path, new: &Download, run: Run<'_>) -> io::Result<Replaced> {
    let (signature, reason) = (signature_of(&new.path), reason_of(&new.path));
    platform::remove_if_present(&signature)?;
    platform::remove_if_present(&reason)?;
    platform::create_new(&signature, &new.signature)?;
    let ended = run(exe, &[FLAG.to_owned(), new.path.to_string_lossy().into_owned()]);
    let why = vetted::read_text(&reason, TEXT_LIMIT).ok().map(|text| one_line(&text));
    let tidied = platform::remove_if_present(&signature).and(platform::remove_if_present(&reason));
    let mut replaced = outcome(ended, why)?;
    if let Err(error) = tidied {
        replaced.notes.push(format!("note: the files beside the download couldn't be removed: {error}"));
    }
    Ok(replaced)
}

/// What the administrator's run came to, from its exit code and the reason it left.
fn outcome(ended: io::Result<u32>, why: Option<String>) -> io::Result<Replaced> {
    let why = why.unwrap_or_else(|| "the administrator's run left no reason".to_owned());
    match ended {
        Ok(code) if code == u32::from(DONE) => Ok(Replaced::default()),
        Ok(code) if code == u32::from(DONE_WITH_NOTE) => Ok(Replaced { notes: vec![format!("note: {why}")] }),
        Ok(code) if code == u32::from(FAILED) => Err(io::Error::other(why)),
        Ok(code) => Err(io::Error::other(format!("the administrator's run ended with code {code}"))),
        Err(error) if elevate::is_declined(&error) => {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "administrator permission wasn't given"))
        }
        Err(error) => Err(io::Error::new(error.kind(), format!("the administrator's run couldn't start: {error}"))),
    }
}

/// What the administrator's half trusts: the release keys, and that an update is newer and for this system.
pub(in crate::app) struct Trust<'a> {
    pub keys: &'a [PublicKey],
    pub running: Version,
    pub target: &'static str,
}

/// What it changes besides the program, passed in so tests need no administrator.
pub(in crate::app) struct System<'a> {
    /// Sets the version the all-users installed-app record shows, when the record is for this program.
    pub record: &'a dyn Fn(&Path, &str) -> io::Result<bool>,
    /// Has the old program, which this run and the one waiting for it still use, deleted later.
    pub delete_later: &'a dyn Fn(&Path) -> io::Result<()>,
}

/// The administrator's half: replaces `exe` with `download` and returns the exit code. A path that isn't a download's
/// gets no reason written beside it: that would be writing where the caller chose.
pub(in crate::app) fn helper(download: &Path, exe: &Path, trust: &Trust<'_>, system: &System<'_>) -> u8 {
    let Ok(download) = named_as_a_download(download).and_then(|()| vetted::plain_file(download)) else {
        return FAILED;
    };
    let (code, why) = match checked_swap(&download, exe, trust) {
        Err(error) => (FAILED, error.to_string()),
        Ok((old, version)) => match after_swap(exe, &old, &version, system) {
            notes if notes.is_empty() => return DONE,
            notes => (DONE_WITH_NOTE, notes.join("; ")),
        },
    };
    let reason = reason_of(&download);
    // with nowhere to say why, the exit code still tells what happened
    drop(platform::remove_if_present(&reason).and_then(|()| platform::create_new(&reason, &one_line(&why))));
    code
}

fn named_as_a_download(path: &Path) -> io::Result<()> {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if name.starts_with(PREFIX) { Ok(()) } else { Err(io::Error::other("it isn't a download")) }
}

/// Checks the signature beside `download`, swaps it in, and returns where the old program went and the new version.
fn checked_swap(download: &Path, exe: &Path, trust: &Trust<'_>) -> io::Result<(PathBuf, String)> {
    let text = vetted::read_text(&signature_of(download), TEXT_LIMIT)
        .map_err(|error| io::Error::new(error.kind(), format!("the signature can't be read: {error}")))?;
    let signature = minisign::parse(&text).map_err(refused)?;
    let key = minisign::signer(&signature, trust.keys).map_err(refused)?;
    let statement = minisign::read_statement(&signature.trusted_comment)
        .filter(|statement| statement.file == asset_name(&statement.version, trust.target))
        .ok_or_else(|| refused("the signature is for another file"))?;
    let version = Version::parse(&statement.version).map_err(|_| refused("the signature names no version"))?;
    if version <= trust.running {
        return Err(refused(format!("version {version} isn't newer than this one")));
    }
    let old = install::swap_in(download, exe, &|copy| check_copy(copy, &signature, &key, &statement))?;
    Ok((old, statement.version))
}

/// Whether the copy beside the program is the signed file.
fn check_copy(copy: &Path, signature: &Signature, key: &PublicKey, statement: &Statement) -> io::Result<()> {
    let found = hashes::of(&platform::read(copy)?);
    if found.blake3 != statement.blake3 {
        return Err(refused("the download changed after it was checked"));
    }
    minisign::check_file(signature, key, &found.blake2b).map_err(refused)
}

/// What is left once the program is replaced; each thing that failed is a sentence.
fn after_swap(exe: &Path, old: &Path, version: &str, system: &System<'_>) -> Vec<String> {
    let mut notes = Vec::new();
    if let Err(error) = (system.record)(exe, version) {
        notes.push(format!("the installed-app list still shows the old version: {error}"));
    }
    if let Err(error) = (system.delete_later)(old) {
        notes.push(format!("the old copy {} couldn't be removed: {error}", old.display()));
    }
    notes
}

fn refused(why: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

fn signature_of(download: &Path) -> PathBuf {
    beside(download, ".minisig")
}

fn reason_of(download: &Path) -> PathBuf {
    beside(download, ".reason")
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    path.with_file_name(name)
}

/// `text` without line breaks or other control characters, which a terminal could act on, and short enough to read.
fn one_line(text: &str) -> String {
    text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).take(250).collect()
}

#[cfg(test)]
mod tests;
