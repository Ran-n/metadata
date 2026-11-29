/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:28.812502
+ Revised: 	2026/11/29 20:09:36.627184
*/

//! The About section: what the program is, which build, who made it, its license and where to find more. Printed by
//! `metadata --about` and shown on the settings screen. A terminal can't show the Breren logo, so the company is
//! named in text.

/// The repository every link points into.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The About lines, `build` saying which build this is (`the windows-x86_64 release build`, `built from source`).
pub fn lines(build: &str) -> Vec<String> {
    let entry = |label: &str, value: String| format!("{label:<11}{value}");
    vec![
        format!("{} {}: {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_DESCRIPTION")),
        entry("Build", build.to_owned()),
        entry("Author", env!("CARGO_PKG_AUTHORS").replace(':', ", ")),
        entry("Publisher", "Made by Breren, https://breren.com".to_owned()),
        entry("License", format!("PayBack License (PBL) v2.0: {REPOSITORY}/blob/main/LICENSE")),
        entry(
            "Includes",
            format!(
                "open-source Rust crates, each under its own license: {REPOSITORY}/blob/main/docs/third-party-licenses.md"
            ),
        ),
        entry("Source", REPOSITORY.to_owned()),
        entry("Releases", format!("{REPOSITORY}/releases")),
        entry("Changes", format!("{REPOSITORY}/blob/main/CHANGELOG.md")),
        entry("Problems", format!("{REPOSITORY}/issues")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_about_lines_name_the_version_build_author_company_license_and_links() {
        let lines = lines("built from source");
        assert_eq!(lines[0], format!("metadata {}: {}", env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_DESCRIPTION")));
        assert_eq!(lines[1], "Build      built from source");
        assert_eq!(lines[2], "Author     Ran# <ran.hash@proton.me>");
        assert_eq!(lines[3], "Publisher  Made by Breren, https://breren.com");
        assert!(lines[4].starts_with("License    PayBack License (PBL) v2.0: https://github.com/Ran-n/metadata/"));
        assert_eq!(lines[6], "Source     https://github.com/Ran-n/metadata");
        assert_eq!(lines[9], "Problems   https://github.com/Ran-n/metadata/issues");
    }
}
