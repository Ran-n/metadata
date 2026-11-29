/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.102005
+ Revised: 	2026/11/29 20:09:35.533050
*/

//! What the updater tells the user: the status line for each outcome of a check, and why an update failed.

use std::fmt;
use std::path::PathBuf;

use crate::model::update::check::Status;
use crate::model::update::target::{APP, VERSION};

/// What a build from source says instead of checking.
pub(in crate::app) const SOURCE_BUILD: &str =
    "This copy was built from source. Update it with git pull and a new build.";

/// Why an update failed, as the sentence the user reads.
#[derive(Debug)]
pub(in crate::app) enum UpdateError {
    /// Every forge failed; each one's reason.
    Check(Vec<String>),
    /// The download's BLAKE3 hash isn't the published one.
    Checksum(String),
    /// The signature is missing, unreadable, by no release key, or for another file.
    NotSigned(String),
    /// The version, why, and the release page.
    Download { version: String, why: String, page: String },
    /// Where the program is, why, and the release page.
    Replace { at: PathBuf, why: String, page: String },
    /// There is no folder for downloads.
    NoCacheFolder,
    /// `--update` on a copy built from source.
    SourceBuild,
    /// `--update` needs a yes, and nobody is there to give it.
    NobodyToAsk,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Check(reasons) => write!(f, "Couldn't check for updates: {}.", reasons.join("; ")),
            Self::Checksum(version) => {
                write!(f, "The download of {APP} {version} didn't match its checksum, so it wasn't installed.")
            }
            Self::NotSigned(version) => write!(
                f,
                "The download of {APP} {version} isn't signed with {APP}'s release key, so it wasn't installed."
            ),
            Self::Download { version, why, page } => {
                write!(f, "{APP} {version} couldn't be downloaded: {why}. Try again, or download it from {page}")
            }
            Self::Replace { at, why, page } => write!(
                f,
                "{APP} couldn't replace itself at {}: {why}. Download it from the release page instead: {page}",
                at.display()
            ),
            Self::NoCacheFolder => write!(f, "cannot tell where downloads go: set LOCALAPPDATA (or HOME) first"),
            Self::SourceBuild => write!(f, "{SOURCE_BUILD}"),
            Self::NobodyToAsk => {
                write!(f, "nobody is there to say yes: run {APP} --update --yes to update without being asked")
            }
        }
    }
}

/// The line that says where this copy stands after a check at `checked` (`14:02`).
pub(in crate::app) fn status_line(status: &Status, checked: &str) -> String {
    match status {
        Status::SourceBuild => SOURCE_BUILD.to_owned(),
        Status::UpToDate => format!("{APP} {VERSION} is up to date (checked {checked})."),
        Status::Available(offer) => {
            format!("{APP} {} is available (checked {checked}): run {APP} --update", offer.release.version)
        }
        Status::NoBuild(version) => format!("{APP} {version} is out, but has no build for this system yet."),
        Status::Skipped(version) => format!("{APP} {version} is available; you chose to skip it (checked {checked})."),
        Status::Failed(reasons) => UpdateError::Check(reasons.clone()).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::*;

    #[test]
    fn every_status_reads_as_a_sentence() {
        assert_eq!(
            status_line(&Status::UpToDate, "14:02"),
            format!("metadata {VERSION} is up to date (checked 14:02).")
        );
        assert_eq!(
            status_line(&Status::NoBuild(Version::new(9, 0, 0)), "14:02"),
            "metadata 9.0.0 is out, but has no build for this system yet."
        );
        assert_eq!(
            status_line(&Status::Skipped(Version::new(9, 0, 0)), "14:02"),
            "metadata 9.0.0 is available; you chose to skip it (checked 14:02)."
        );
        let failed =
            Status::Failed(vec!["GitHub: the server answered 429".into(), "GitLab: the request timed out".into()]);
        assert_eq!(
            status_line(&failed, "14:02"),
            "Couldn't check for updates: GitHub: the server answered 429; GitLab: the request timed out."
        );
        assert_eq!(status_line(&Status::SourceBuild, "14:02"), SOURCE_BUILD);
    }

    #[test]
    fn failures_name_the_version_and_where_to_go_instead() {
        let page = "https://example.com/r".to_owned();
        let download = UpdateError::Download { version: "9.0.0".into(), why: "the request timed out".into(), page };
        assert_eq!(
            download.to_string(),
            "metadata 9.0.0 couldn't be downloaded: the request timed out. Try again, or download it from https://example.com/r"
        );
        let replace = UpdateError::Replace { at: PathBuf::from("m"), why: "denied".into(), page: "p".into() };
        assert_eq!(
            replace.to_string(),
            "metadata couldn't replace itself at m: denied. Download it from the release page instead: p"
        );
        assert!(UpdateError::Checksum("9.0.0".into()).to_string().contains("didn't match its checksum"));
        assert!(UpdateError::NoCacheFolder.to_string().starts_with("cannot tell where downloads go"));
        assert_eq!(UpdateError::SourceBuild.to_string(), SOURCE_BUILD);
        assert!(
            UpdateError::NotSigned("9.0.0".into()).to_string().contains("isn't signed with metadata's release key")
        );
    }
}
