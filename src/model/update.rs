/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:15.699292
+ Revised: 	2026/11/29 20:09:38.159066
*/

//! The updater's rules as pure functions: no network, files or clock.
//!
//! - [`target`]: the systems a release is built for, which one this build is and the names of its files.
//! - [`release`]: a release as a forge describes it, read from GitHub's and GitLab's answers.
//! - [`check`]: what the answers mean for this copy: up to date, an update to offer, nothing built for it.
//! - [`signature`]: the release keys and the minisign-format signatures that prove a download is genuine.
//! - [`schedule`]: when the daily check is due.

pub mod check;
pub mod release;
pub mod schedule;
pub mod signature;
pub mod target;

/// The variables a debug build reads so tests can run the whole updater against a local server; a release build
/// ignores every one of them.
pub mod overrides {
    /// Act as the release build for this target.
    pub const RELEASE_TARGET: &str = "METADATA_RELEASE_TARGET";
    /// `<github-url>|<gitlab-url>`: ask these instead, plain HTTP allowed.
    pub const SOURCES: &str = "METADATA_UPDATE_SOURCES";
    /// Trust this public key instead of the built-in ones.
    pub const KEY: &str = "METADATA_UPDATE_KEY";
    /// Keep downloads and the last check here instead of the cache folder.
    pub const DIR: &str = "METADATA_UPDATE_DIR";

    /// `value`, in a debug build only.
    pub fn in_debug(value: Option<String>) -> Option<String> {
        value.filter(|_| cfg!(debug_assertions))
    }
}
