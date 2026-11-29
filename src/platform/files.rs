/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 18:55:29.492382
+ Revised: 	2026/11/29 20:31:51.797992
*/

//! Reading files, and replacing them all at once.
//!
//! A file is never rewritten in place. The new content goes to a temporary file in the same folder, which is then
//! renamed over the original: a rename within one folder is atomic, so a crash, a killed process or a full disk
//! leaves either the old file or the new one, never a mix. The temporary file gets the original's permissions (a
//! script stays executable), and a symbolic link is followed, so the file it points to is the one replaced.
//! The data isn't flushed to disk before the rename, which keeps each run fast; a power cut right after a write can
//! still lose that write, as with any editor that doesn't flush.

use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;

/// The file's bytes.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    fs::read(path)
}

/// Whether `error` says there is no such file: Windows reports a file standing where a folder would be as not found,
/// Unix as not a directory.
fn absent(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}

/// The file's bytes, or `None` when it doesn't exist (also when a file stands where one of its folders would be).
pub fn read_if_present(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if absent(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Replaces the file's content all at once (see the module notes). A read-only file is refused, not replaced.
pub fn replace(path: &Path, content: &str) -> io::Result<()> {
    let permissions = permissions_to_keep(path)?;
    // follow a symbolic link to the file it names; a file that doesn't exist yet has no link to follow
    let target = if permissions.is_some() { fs::canonicalize(path)? } else { path.to_owned() };
    let temp = temp_beside(&target);
    let written = write_new(&temp, content, permissions).and_then(|()| fs::rename(&temp, &target));
    match written {
        Ok(()) => Ok(()),
        Err(error) => Err(with_cleanup(&temp, error, fs::remove_file(&temp))),
    }
}

/// [`replace`], creating the file's folder first when it is missing.
pub fn replace_creating_folder(path: &Path, content: &str) -> io::Result<()> {
    // `create_dir_all("")`, for a bare file name, succeeds without doing anything
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    replace(path, content)
}

/// Writes a new file, creating its folder first. Only a file already at `path` is an `AlreadyExists` error (and is
/// kept); something other than a folder where the folder goes is `NotADirectory`.
pub fn create_new(path: &Path, content: &str) -> io::Result<()> {
    let make_folder = |folder| fs::create_dir_all(folder).map_err(|error| folder_error(error, folder));
    path.parent().map_or(Ok(()), make_folder)?;
    write_new(path, content, None)
}

/// `create_dir_all` reports a file in the folder's place as `AlreadyExists`, which would read as the file being there.
fn folder_error(error: io::Error, folder: &Path) -> io::Error {
    match error.kind() {
        io::ErrorKind::AlreadyExists => {
            io::Error::new(io::ErrorKind::NotADirectory, format!("{} is not a folder", folder.display()))
        }
        _ => error,
    }
}

/// Removes the file; one that is already gone counts as removed.
pub fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The existing file's permissions (through a symbolic link), `None` for a new file; an error for a read-only one.
fn permissions_to_keep(path: &Path) -> io::Result<Option<Permissions>> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.permissions().readonly() => {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"))
        }
        Ok(metadata) => Ok(Some(metadata.permissions())),
        Err(error) if absent(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// A hidden name in the same folder, unique to this process: `.name.12345.metadata-tmp`.
fn temp_beside(target: &Path) -> PathBuf {
    let name = target.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    target.with_file_name(format!(".{name}.{}.metadata-tmp", process::id()))
}

fn write_new(temp: &Path, content: &str, permissions: Option<Permissions>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(content.as_bytes())?;
    drop(file);
    match permissions {
        Some(permissions) => fs::set_permissions(temp, permissions),
        None => Ok(()),
    }
}

/// The error of a failed replace, after the temporary file was removed (`removal`); names both errors when the
/// removal failed too. A temporary file that was never made counts as removed.
fn with_cleanup(temp: &Path, error: io::Error, removal: io::Result<()>) -> io::Error {
    match removal {
        Err(cleanup) if cleanup.kind() != io::ErrorKind::NotFound => io::Error::new(
            error.kind(),
            format!("{error}; the temporary file {} could not be removed either: {cleanup}", temp.display()),
        ),
        _ => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        PathBuf::from(".a.1.metadata-tmp")
    }

    #[test]
    fn a_missing_file_or_a_file_in_a_folders_place_is_absent_and_other_errors_are_not() {
        assert!(absent(&io::Error::from(io::ErrorKind::NotFound)));
        assert!(absent(&io::Error::from(io::ErrorKind::NotADirectory)));
        assert!(!absent(&io::Error::from(io::ErrorKind::PermissionDenied)));
    }

    #[test]
    fn only_a_file_in_the_folders_place_changes_the_folder_error() {
        let folder = Path::new("settings");
        let taken = folder_error(io::Error::from(io::ErrorKind::AlreadyExists), folder);
        assert_eq!(
            (taken.kind(), taken.to_string()),
            (io::ErrorKind::NotADirectory, "settings is not a folder".into())
        );
        let denied = folder_error(io::Error::from(io::ErrorKind::PermissionDenied), folder);
        assert_eq!(denied.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_removed_or_never_made_temporary_file_leaves_the_error_as_it_was() {
        for removal in [Ok(()), Err(io::Error::from(io::ErrorKind::NotFound))] {
            let error = with_cleanup(&temp(), io::Error::other("disk full"), removal);
            assert_eq!(error.to_string(), "disk full");
        }
    }

    #[test]
    fn a_temporary_file_that_cannot_be_removed_is_named_in_the_error() {
        let removal = Err(io::Error::from(io::ErrorKind::PermissionDenied));
        let error = with_cleanup(&temp(), io::Error::other("disk full"), removal);
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert!(error.to_string().starts_with("disk full; the temporary file .a.1.metadata-tmp could not be removed"));
    }
}
