/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:28.923036
+ Revised: 	2026/12/24 19:29:59.004007
*/

//! The installed-app record the Windows installer writes (Settings → Apps lists it, with its version). After an
//! in-app update the record would go on naming the version the installer put there, so the updater corrects it. A
//! portable copy has no record, and a record for an installation elsewhere is left alone.

use std::io;
use std::path::Path;

/// Whose record: an installation for one user is recorded for that user, one for all users for the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Users {
    /// `HKEY_CURRENT_USER`.
    One,
    /// `HKEY_LOCAL_MACHINE`, which only an administrator may change.
    All,
}

/// The record's key, for either of [`Users`], for the installer with the application id `app_id`.
pub fn record_key(app_id: &str) -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{app_id}_is1")
}

/// Whether the record changed: sets the version in the record at `key` to `version` when that record is the
/// installation `exe` belongs to; `false` when there is no record or it is for a copy elsewhere.
#[cfg(windows)]
pub fn correct_version(users: Users, key: &str, exe: &Path, version: &str) -> io::Result<bool> {
    let hive = match users {
        Users::One => windows_registry::CURRENT_USER,
        Users::All => windows_registry::LOCAL_MACHINE,
    };
    // read first: another copy's all-users record must not fail for want of a right this copy doesn't need
    let record = match hive.options().read().open(key) {
        Ok(record) => record,
        Err(error) => {
            let error = io::Error::from(error);
            return if error.kind() == io::ErrorKind::NotFound { Ok(false) } else { Err(error) };
        }
    };
    let location = record.get_string("InstallLocation").map_err(io::Error::from)?;
    if !installed_in(Path::new(location.trim_end_matches('\\')), exe) {
        return Ok(false);
    }
    let record = hive.options().write().open(key).map_err(io::Error::from)?;
    record.set_string("DisplayVersion", version).map_err(io::Error::from)?;
    Ok(true)
}

/// Elsewhere there is no installer record.
#[cfg(not(windows))]
pub fn correct_version(_users: Users, _key: &str, _exe: &Path, _version: &str) -> io::Result<bool> {
    Ok(false)
}

/// Whether `exe` is directly in `folder`, the two compared as the file system resolves them.
#[cfg_attr(all(not(windows), not(test)), expect(dead_code, reason = "only Windows has installer records"))]
fn installed_in(folder: &Path, exe: &Path) -> bool {
    let parent = exe.parent().and_then(|parent| parent.canonicalize().ok());
    parent.is_some() && parent == folder.canonicalize().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_key_is_the_installers_uninstall_key() {
        assert_eq!(record_key("{ABC}"), r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{ABC}_is1");
    }

    #[test]
    fn a_program_is_installed_in_its_own_folder_only() {
        let dir = tempfile::tempdir().expect("a folder");
        let exe = dir.path().join("metadata.exe");
        assert!(installed_in(dir.path(), &exe));
        assert!(!installed_in(&dir.path().join("other"), &exe));
        assert!(!installed_in(dir.path(), Path::new("metadata.exe")));
    }

    /// A scratch record under `HKEY_CURRENT_USER`, deleted when dropped.
    #[cfg(windows)]
    struct ScratchRecord(String);

    #[cfg(windows)]
    impl Drop for ScratchRecord {
        fn drop(&mut self) {
            drop(windows_registry::CURRENT_USER.remove_tree(&self.0));
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_record_of_this_installation_gets_the_new_version_and_others_stay() {
        let dir = tempfile::tempdir().expect("a folder");
        let scratch = ScratchRecord(format!(r"Software\metadata-test-{}", std::process::id()));
        let key = format!(r"{}\record", scratch.0);
        let record = windows_registry::CURRENT_USER.create(&key).expect("a scratch record");
        record.set_string("InstallLocation", format!("{}\\", dir.path().display())).expect("set");
        record.set_string("DisplayVersion", "0.1.0").expect("set");
        let exe = dir.path().join("metadata.exe");
        assert!(correct_version(Users::One, &key, &exe, "0.2.0").expect("corrected"));
        assert_eq!(record.get_string("DisplayVersion").expect("read"), "0.2.0");
        let elsewhere = dir.path().join("sub").join("metadata.exe");
        assert!(!correct_version(Users::One, &key, &elsewhere, "0.3.0").expect("left alone"));
        assert_eq!(record.get_string("DisplayVersion").expect("read"), "0.2.0");
        assert!(!correct_version(Users::One, &format!(r"{}\missing", scratch.0), &exe, "0.3.0").expect("no record"));
        record.remove_value("InstallLocation").expect("removed");
        assert!(correct_version(Users::One, &key, &exe, "0.3.0").is_err(), "a record without its folder is an error");
    }
}
