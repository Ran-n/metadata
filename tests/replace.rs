// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 18:55:29.536409
//+ Revised: 	2026/11/28 18:57:35.616517
// -----------------------------------------------------------------------------

//! `platform::replace`: files are swapped in whole, keep their permissions, follow links and leave nothing behind.

use std::fs;
use std::path::Path;

use metadata::platform::{replace, replace_creating_folder};

/// Every name in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("readable folder")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn replace_swaps_the_content_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("a.sh");
    fs::write(&path, "old\n").expect("written");
    replace(&path, "new\n").expect("replaced");
    assert_eq!(fs::read_to_string(&path).expect("readable"), "new\n");
    assert_eq!(names(dir.path()), ["a.sh"]);
}

#[test]
fn replace_creates_a_missing_file() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("new.toml");
    replace(&path, "x\n").expect("created");
    assert_eq!(fs::read_to_string(&path).expect("readable"), "x\n");
}

#[test]
fn replace_creating_folder_makes_the_folders() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("a").join("b").join("config.toml");
    replace_creating_folder(&path, "x\n").expect("created");
    assert_eq!(fs::read_to_string(&path).expect("readable"), "x\n");
}

#[test]
fn a_read_only_file_is_refused_and_left_whole() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("a.sh");
    fs::write(&path, "old\n").expect("written");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).expect("made read-only");
    let error = replace(&path, "new\n").expect_err("a read-only file is refused");
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read_to_string(&path).expect("readable"), "old\n");
    assert_eq!(names(dir.path()), ["a.sh"]);
}

#[test]
fn a_failed_rename_removes_the_temporary_file() {
    // The target is a folder, so the rename over it fails after the temporary file was written.
    let dir = tempfile::tempdir().expect("a temporary folder");
    let target = dir.path().join("folder");
    fs::create_dir(&target).expect("folder made");
    assert!(replace(&target, "x").is_err());
    assert_eq!(names(dir.path()), ["folder"]);
}

#[cfg(unix)]
#[test]
fn an_executable_script_stays_executable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("a.sh");
    fs::write(&path, "old\n").expect("written");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("made executable");
    replace(&path, "new\n").expect("replaced");
    assert_eq!(fs::metadata(&path).expect("metadata").permissions().mode() & 0o777, 0o755);
}

#[test]
fn a_symbolic_link_is_followed_and_kept() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let real = dir.path().join("real.sh");
    let link = dir.path().join("link.sh");
    fs::write(&real, "old\n").expect("written");
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&real, &link);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&real, &link);
    if let Err(error) = made {
        // Windows allows symbolic links only with Developer Mode or as administrator.
        eprintln!("skipped: cannot make a symbolic link here ({error})");
        return;
    }
    replace(&link, "new\n").expect("replaced through the link");
    assert_eq!(fs::read_to_string(&real).expect("readable"), "new\n");
    assert!(fs::symlink_metadata(&link).expect("metadata").file_type().is_symlink());
}

#[test]
fn a_missing_folder_fails_and_creates_nothing() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let error = replace(&dir.path().join("missing").join("a.sh"), "x").expect_err("no folder to write in");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(names(dir.path()).is_empty());
}

#[test]
fn a_path_that_cannot_name_a_file_fails() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let file = dir.path().join("plain");
    fs::write(&file, "x").expect("written");
    // a file used as a folder: refused by every system
    assert!(replace(&file.join("a.sh"), "x").is_err());
    assert_eq!(fs::read_to_string(&file).expect("readable"), "x");
}
