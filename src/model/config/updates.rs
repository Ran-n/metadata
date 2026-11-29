/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.264008
+ Revised: 	2026/11/29 20:09:37.821897
*/

//! The updater's settings: whether it checks once a day on its own, and the version the user chose to skip.

use semver::Version;

use super::syntax::{key_line, parse_string, quote, with_line, without_comment, without_line};
use super::{BadLine, Switch};

/// The key that turns the daily check on or off.
pub(super) const CHECK_AUTOMATICALLY: &str = "check_automatically";
/// The key that holds the skipped version.
pub(super) const SKIPPED_VERSION: &str = "skipped_version";
/// The longest skipped version kept; anything longer is no version a release would have.
const MAX_VERSION_LENGTH: usize = 64;

/// Whether the daily check runs; on when the line is missing.
pub fn check_automatically(text: &str) -> Result<Switch, BadLine> {
    let Some((index, value)) = key_line(text, CHECK_AUTOMATICALLY) else { return Ok(Switch::On) };
    match without_comment(value) {
        "true" => Ok(Switch::On),
        "false" => Ok(Switch::Off),
        _ => Err(BadLine { line: index + 1, expected: "check_automatically = true (or false)" }),
    }
}

/// The version the user skipped, or `None` when there is no line.
pub fn skipped_version(text: &str) -> Result<Option<String>, BadLine> {
    let Some((index, value)) = key_line(text, SKIPPED_VERSION) else { return Ok(None) };
    let bad = BadLine { line: index + 1, expected: "skipped_version = \"1.2.3\" (a version)" };
    let version = parse_string(value).ok_or(bad.clone())?;
    let valid = version.len() <= MAX_VERSION_LENGTH && Version::parse(&version).is_ok();
    if valid { Ok(Some(version)) } else { Err(bad) }
}

/// `text` with its `check_automatically` line set to `switch`.
pub fn with_check_automatically(text: &str, switch: Switch) -> String {
    with_line(text, CHECK_AUTOMATICALLY, if switch == Switch::On { "true" } else { "false" })
}

/// `text` with its `skipped_version` line set to `version`, or removed for `None`.
pub fn with_skipped_version(text: &str, version: Option<&str>) -> String {
    match version {
        Some(version) => with_line(text, SKIPPED_VERSION, &quote(version)),
        None => without_line(text, SKIPPED_VERSION),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_daily_check_is_on_unless_turned_off() {
        assert_eq!(check_automatically(""), Ok(Switch::On));
        assert_eq!(check_automatically("check_automatically = false # quiet"), Ok(Switch::Off));
        assert_eq!(check_automatically("check_automatically = true"), Ok(Switch::On));
        let bad = check_automatically("a = 1\ncheck_automatically = yes");
        assert_eq!(bad, Err(BadLine { line: 2, expected: "check_automatically = true (or false)" }));
    }

    #[test]
    fn a_skipped_version_must_be_a_version() {
        assert_eq!(skipped_version(""), Ok(None));
        assert_eq!(skipped_version("skipped_version = \"1.2.3\""), Ok(Some("1.2.3".to_owned())));
        let long = format!("skipped_version = \"1.2.3-{}\"", "a".repeat(64));
        for bad in ["skipped_version = 1.2.3", "skipped_version = \"latest\"", long.as_str()] {
            assert!(skipped_version(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cleared_skip_removes_its_line_and_keeps_the_rest() {
        let text = "# mine\nskipped_version = \"1.0.0\"\nauthor = \"A\"\n";
        assert_eq!(with_skipped_version(text, None), "# mine\nauthor = \"A\"\n");
        assert_eq!(with_skipped_version("", Some("2.0.0")).lines().last(), Some("skipped_version = \"2.0.0\""));
        assert_eq!(with_check_automatically("", Switch::Off).lines().last(), Some("check_automatically = false"));
    }
}
