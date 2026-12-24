/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.404697
+ Revised: 	2026/12/24 23:06:58.881169
*/

//! Putting a downloaded program in place of the running one, and the folder downloads go to.
//!
//! The new program is first copied whole beside the old one, so a full disk fails before anything is moved. Only
//! then is the old program moved aside and the copy renamed into its place; if that rename fails, the old program is
//! put back. A running program can't be deleted on Windows, so there the old copy is deleted once the program exits.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime};

/// Whether files can be made beside `target`: access denied means its folder is an administrator's.
pub fn probe_beside(target: &Path) -> io::Result<()> {
    let probe = sibling(target, "probe");
    fs::OpenOptions::new().write(true).create_new(true).open(&probe)?;
    fs::remove_file(&probe)
}

/// Replaces the program at `target` with the file `new`, and returns where the old program was moved. Nothing moves
/// unless `check` accepts the copy made beside `target`, so the bytes checked are the bytes put in place.
pub fn swap_in(new: &Path, target: &Path, check: &dyn Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    swap(target, &|beside| fs::copy(new, beside).and_then(|_| check(beside)))
}

/// Replaces the program at `target` with one made of `bytes`, and returns where the old program was moved.
pub fn swap_in_bytes(bytes: &[u8], target: &Path) -> io::Result<PathBuf> {
    swap(target, &|beside| {
        crate::platform::remove_if_present(beside)?;
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(beside)?;
        file.write_all(bytes)?;
        file.sync_all()
    })
}

/// The swap itself; `make` puts the new program beside the old one.
fn swap(target: &Path, make: &dyn Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let beside = sibling(target, "new");
    let old = sibling(target, "old");
    if let Err(error) = make(&beside).and_then(|()| make_executable(&beside)).and_then(|()| fs::rename(target, &old)) {
        return Err(cleaned(error, crate::platform::remove_if_present(&beside)));
    }
    if let Err(error) = fs::rename(&beside, target) {
        let restored = fs::rename(&old, target);
        return Err(cleaned(cleaned(error, restored), fs::remove_file(&beside)));
    }
    Ok(old)
}

/// Deletes the old copy of the running program: at once where the system allows it, else when the program exits.
pub fn remove_running_old(old: &Path) -> io::Result<()> {
    if cfg!(windows) { self_replace::self_delete_at(old) } else { fs::remove_file(old) }
}

/// Deletes a file that is not the running program.
pub fn remove_file(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}

/// The running program's own path.
pub fn current_exe() -> io::Result<PathBuf> {
    std::env::current_exe()
}

/// Deletes the files in `folder` whose names start with `prefix` and that are older than `age`; a younger one may be
/// another run's download in progress. Returns each file that couldn't be deleted, with the reason.
pub fn remove_old_files(folder: &Path, prefix: &str, age: Duration) -> Vec<(PathBuf, io::Error)> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let now = SystemTime::now();
    let stale = |path: &Path| {
        let modified = fs::metadata(path).and_then(|metadata| metadata.modified()).ok();
        modified.and_then(|time| now.duration_since(time).ok()).is_some_and(|elapsed| elapsed > age)
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file() && path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(prefix))
        })
        .filter(|path| stale(path))
        .filter_map(|path| fs::remove_file(&path).err().map(|error| (path, error)))
        .collect()
}

/// A new, empty file in `folder` (made if missing) named `<prefix><process id>-<n>`, and its path.
pub fn create_temp(folder: &Path, prefix: &str) -> io::Result<(fs::File, PathBuf)> {
    fs::create_dir_all(folder)?;
    for attempt in 0..100 {
        let path = folder.join(format!("{prefix}{}-{attempt}", process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, path)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name for the download"))
}

/// `.metadata.new-12345` beside `target`.
fn sibling(target: &Path, what: &str) -> PathBuf {
    let name = target.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    target.with_file_name(format!(".{name}.{what}-{}", process::id()))
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// `error`, naming `cleanup`'s error too when tidying up after it failed.
fn cleaned(error: io::Error, cleanup: io::Result<()>) -> io::Error {
    match cleanup {
        Ok(()) => error,
        Err(also) => io::Error::new(error.kind(), format!("{error}; tidying up failed too: {also}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_tidy_up_is_named_after_the_error() {
        let error = || io::Error::new(io::ErrorKind::NotFound, "gone");
        assert_eq!(cleaned(error(), Ok(())).to_string(), "gone");
        let both = cleaned(error(), Err(io::Error::other("locked")));
        assert_eq!(
            (both.kind(), both.to_string()),
            (io::ErrorKind::NotFound, "gone; tidying up failed too: locked".into())
        );
    }
}
