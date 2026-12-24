/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:17.089953
+ Revised: 	2026/12/24 19:29:58.302317
*/

//! Access to the operating system: files (`files`, replaced atomically), the terminal (`terminal`), the text editor
//! (`editor`), the network (`http`), replacing the program (`install`), as an
//! administrator where that takes one (`elevate`, `vetted`), random keys and hidden input (`secret`),
//! environment variables, the settings and cache folders, and the clock.

mod editor;
pub mod elevate;
mod files;
mod git;
pub mod http;
pub mod install;
pub mod install_record;
mod secret;
mod terminal;
pub mod vetted;

use std::env;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeZone};

pub use editor::{editor_command, run_editor};
pub use files::{create_new, read, read_if_present, remove_if_present, replace, replace_creating_folder};
pub use git::repo_configs;
pub use secret::{random_key, read_secret};
pub use terminal::{ask, ask_with, is_interactive};

/// How a header writes the date and time: `2026/11/26 08:21:17.353267`.
const TIMESTAMP_FORMAT: &str = "%Y/%m/%d %H:%M:%S%.6f";

/// The value of environment variable `key`; `None` when it is unset or not valid Unicode.
pub fn env_var(key: &str) -> Option<String> {
    env::var(key).ok()
}

/// The operating-system family, which decides where the settings file lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Windows,
    Unix,
}

/// The family this program was built for.
pub const FAMILY: Family = if cfg!(windows) { Family::Windows } else { Family::Unix };

/// The settings file's path: `METADATA_CONFIG` when set, else `%APPDATA%\metadata\config.toml` on Windows and
/// `$XDG_CONFIG_HOME/metadata/config.toml` or `~/.config/metadata/config.toml` elsewhere. `None` when none of the
/// variables it needs is set. `var` reads an environment variable (a parameter so tests can choose them).
pub fn config_path(var: impl Fn(&str) -> Option<String>, family: Family) -> Option<PathBuf> {
    let set = |key: &str| var(key).filter(|value| !value.trim().is_empty()).map(PathBuf::from);
    if let Some(path) = set("METADATA_CONFIG") {
        return Some(path);
    }
    let base = match family {
        Family::Windows => set("APPDATA"),
        Family::Unix => set("XDG_CONFIG_HOME").or_else(|| set("HOME").map(|home| home.join(".config"))),
    };
    base.map(|base| base.join("metadata").join("config.toml"))
}

/// The local date and time, to the microsecond.
pub fn local_timestamp() -> String {
    Local::now().format(TIMESTAMP_FORMAT).to_string()
}

/// The folder for files the program can always make again (downloads, the last update check): `%LOCALAPPDATA%\metadata`
/// on Windows, `$XDG_CACHE_HOME/metadata` or `~/.cache/metadata` elsewhere. `None` when none of those is set.
pub fn cache_dir(var: impl Fn(&str) -> Option<String>, family: Family) -> Option<PathBuf> {
    let set = |key: &str| var(key).filter(|value| !value.trim().is_empty()).map(PathBuf::from);
    let base = match family {
        Family::Windows => set("LOCALAPPDATA"),
        Family::Unix => set("XDG_CACHE_HOME").or_else(|| set("HOME").map(|home| home.join(".cache"))),
    };
    base.map(|base| base.join("metadata"))
}

/// Seconds since 1970, by the system clock.
pub fn now_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

/// The local time of day `seconds` (since 1970) fall on, as `14:02`.
pub fn local_time_of_day(seconds: u64) -> String {
    let at = i64::try_from(seconds).ok().and_then(|seconds| Local.timestamp_opt(seconds, 0).single());
    at.map_or_else(|| "--:--".to_owned(), |at| at.format("%H:%M").to_string())
}
