// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 19:25:50.411696
//+ Revised: 	2026/11/28 19:25:50.411696
// -----------------------------------------------------------------------------

//! Finding a file's git repository and reading its own config, without running git.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The text of the repository config that applies to `file`: `.git/config` of the nearest folder above it that has
/// a `.git`, plus the main repository's config when that `.git` is a worktree's or submodule's `gitdir:` file. Empty
/// when `file` isn't in a repository.
pub fn repo_configs(file: &Path) -> io::Result<Vec<String>> {
    let Some(git_dir) = find_git_dir(file)? else { return Ok(Vec::new()) };
    let mut dirs = Vec::new();
    // a worktree's own folder names the main repository's folder in `commondir`; its config comes first
    if let Some(common) = read_optional(&git_dir.join("commondir"))? {
        dirs.push(git_dir.join(common.trim()));
    }
    dirs.push(git_dir);
    let mut configs = Vec::new();
    for dir in dirs {
        let path = dir.join("config");
        if let Some(text) = read_optional(&path)? {
            configs.push(text);
        }
    }
    Ok(configs)
}

/// The git folder of the repository holding `file` (a file or a folder).
fn find_git_dir(file: &Path) -> io::Result<Option<PathBuf>> {
    let absolute = fs::canonicalize(file)?;
    let start = if absolute.is_dir() { absolute.as_path() } else { absolute.parent().unwrap_or(&absolute) };
    for folder in start.ancestors() {
        let dot_git = folder.join(".git");
        if dot_git.is_dir() {
            return Ok(Some(dot_git));
        }
        if let Some(text) = read_optional(&dot_git)? {
            let Some(target) = text.trim().strip_prefix("gitdir:") else { continue };
            return Ok(Some(folder.join(target.trim())));
        }
    }
    Ok(None)
}

/// The file's text, or `None` when it doesn't exist or is a folder.
fn read_optional(path: &Path) -> io::Result<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    fs::read_to_string(path).map(Some)
}
