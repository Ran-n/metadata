/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:15.767507
+ Revised: 	2026/11/29 20:09:40.434434
*/

//! The systems releases are built for, and the names of each release file. This is the one place both are spelled
//! out: the updater looks for these names and `metadata-sign` signs them.

/// Every system a release has a build for, as `<os>-<arch>`.
pub const TARGETS: [&str; 6] =
    ["windows-x86_64", "windows-aarch64", "linux-x86_64", "linux-aarch64", "macos-x86_64", "macos-aarch64"];

/// The program's name, which starts every release file name.
pub const APP: &str = "metadata";

/// The version of this copy, from the manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Windows installer's application id, the same in every version so a newer installer upgrades in place.
pub const WINDOWS_APP_ID: &str = "{732AAAB3-82D6-4558-BAF6-A447CD454CD0}";

/// `name` when it is one of [`TARGETS`].
pub fn known(name: &str) -> Option<&'static str> {
    TARGETS.iter().copied().find(|target| *target == name)
}

/// The portable program for `target` in release `version`: `metadata-0.2.0-windows-x86_64-portable.exe`.
pub fn asset_name(version: &str, target: &str) -> String {
    let extension = if target.starts_with("windows-") { ".exe" } else { "" };
    format!("{APP}-{version}-{target}-portable{extension}")
}

/// The installer for `target` in release `version`: `metadata-0.2.0-windows-x86_64-setup.exe` on Windows, a
/// `…-setup.sh` script elsewhere. It installs the same program as the portable file.
pub fn setup_name(version: &str, target: &str) -> String {
    let extension = if target.starts_with("windows-") { "exe" } else { "sh" };
    format!("{APP}-{version}-{target}-setup.{extension}")
}

/// The BLAKE3 checksum file published beside `asset`.
pub fn checksum_name(asset: &str) -> String {
    format!("{asset}.b3")
}

/// The minisign-format signature file published beside `asset`.
pub fn signature_name(asset: &str) -> String {
    format!("{asset}.minisig")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_assets_end_in_exe_and_the_others_have_no_extension() {
        assert_eq!(asset_name("1.2.3", "windows-x86_64"), "metadata-1.2.3-windows-x86_64-portable.exe");
        assert_eq!(asset_name("1.2.3-rc.1", "linux-aarch64"), "metadata-1.2.3-rc.1-linux-aarch64-portable");
        assert_eq!(setup_name("1.2.3", "windows-aarch64"), "metadata-1.2.3-windows-aarch64-setup.exe");
        assert_eq!(setup_name("1.2.3", "macos-aarch64"), "metadata-1.2.3-macos-aarch64-setup.sh");
        assert_eq!(checksum_name("a"), "a.b3");
        assert_eq!(signature_name("a"), "a.minisig");
    }

    #[test]
    fn only_listed_targets_are_known() {
        assert_eq!(known("macos-aarch64"), Some("macos-aarch64"));
        assert_eq!(known("plan9-mips"), None);
        assert_eq!(known(""), None);
    }
}
