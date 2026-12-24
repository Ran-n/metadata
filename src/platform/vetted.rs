/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 19:29:52.016759
+ Revised: 	2026/12/24 23:06:58.908843
*/

//! Reading files another account may have written, as an administrator: only an ordinary file, never a link, directly
//! in a folder that isn't a link either, so the reader can't be led elsewhere. What makes a file trusted is its
//! signature, checked by the caller.

use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// `path` in its canonical form, when it is an ordinary file directly in a folder that isn't a link.
pub fn plain_file(path: &Path) -> io::Result<PathBuf> {
    let folder = path.parent().ok_or_else(|| refused("it has no folder"))?;
    let (file, place) = (fs::symlink_metadata(path)?, fs::symlink_metadata(folder)?);
    if is_link(&file) || !file.is_file() {
        return Err(refused("it is a link, or not a file"));
    }
    if is_link(&place) || !place.is_dir() {
        return Err(refused("its folder is a link"));
    }
    let real = fs::canonicalize(path)?;
    if real.parent() == Some(fs::canonicalize(folder)?.as_path()) {
        Ok(real)
    } else {
        Err(refused("it isn't directly in its folder"))
    }
}

/// The text of the ordinary file `path`, which may hold at most `limit` bytes.
pub fn read_text(path: &Path, limit: u64) -> io::Result<String> {
    String::from_utf8(read(path, limit)?).map_err(|_| refused("it isn't text"))
}

/// The bytes of the ordinary file `path`, at most `limit` of them.
pub fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    // one handle, read no further than the limit: the file can grow after it was looked at
    File::open(plain_file(path)?)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(refused("it is too large"));
    }
    Ok(bytes)
}

fn refused(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

/// A symbolic link, a junction or any other reparse point.
#[cfg(windows)]
fn is_link(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    metadata.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why<T: std::fmt::Debug>(result: io::Result<T>) -> String {
        result.expect_err("refused").to_string()
    }

    #[test]
    fn an_ordinary_file_is_read_up_to_its_limit() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("a");
        fs::write(&path, "text").expect("written");
        assert_eq!(read_text(&path, 4).expect("read"), "text");
        assert_eq!(why(read_text(&path, 3)), "it is too large");
        fs::write(&path, [0xff]).expect("written");
        assert_eq!(why(read_text(&path, 3)), "it isn't text");
    }

    #[test]
    fn a_folder_or_a_missing_file_is_refused() {
        let dir = tempfile::tempdir().expect("a folder");
        assert_eq!(why(plain_file(dir.path())), "it is a link, or not a file");
        assert_eq!(plain_file(&dir.path().join("no")).expect_err("missing").kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_file_reached_through_a_linked_folder_is_refused() {
        let (real, base) = (tempfile::tempdir().expect("a folder"), tempfile::tempdir().expect("a folder"));
        fs::write(real.path().join("a"), "x").expect("written");
        let link = base.path().join("link");
        link_folder(real.path(), &link);
        assert_eq!(why(plain_file(&link.join("a"))), "its folder is a link");
    }

    /// A junction, which any Windows user can make, or a symbolic link elsewhere.
    #[cfg(windows)]
    fn link_folder(real: &Path, link: &Path) {
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).args([link, real]).output();
        assert!(made.expect("cmd runs").status.success(), "the junction couldn't be made");
    }

    #[cfg(not(windows))]
    fn link_folder(real: &Path, link: &Path) {
        std::os::unix::fs::symlink(real, link).expect("linked");
    }
}
