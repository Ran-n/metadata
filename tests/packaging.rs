/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:28.987601
+ Revised: 	2026/11/29 20:09:51.728764
*/

//! The setups and the release workflow agree with the code: one application id, every release target built, the
//! expected number of release files, and a setup that recognises each Linux and macOS system.

use std::fs;
use std::path::Path;

use metadata::model::update::target::{TARGETS, WINDOWS_APP_ID};

fn read(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("a packaging file")
}

#[test]
fn the_windows_setup_and_its_test_use_the_application_id_the_updater_corrects() {
    // Inno Setup writes a literal { as {{
    assert!(read("packaging/windows/metadata.iss").contains(&format!("AppId={{{WINDOWS_APP_ID}")));
    assert!(read("packaging/windows/test-installer.ps1").contains(&format!(r"Uninstall\{WINDOWS_APP_ID}_is1")));
}

#[test]
fn the_release_workflow_builds_every_target_and_expects_every_file() {
    let workflow = read(".github/workflows/release.yml");
    for target in TARGETS {
        assert!(workflow.contains(&format!("{{ target: {target}, ")), "{target} isn't built");
    }
    let files = TARGETS.len() * 4;
    assert!(workflow.contains(&format!("[ \"$count\" -eq {files} ]")), "the draft should have {files} files");
}

#[test]
fn the_unix_setup_knows_each_linux_and_macos_target() {
    let setup = read("packaging/unix/setup.sh.in");
    let build = read("packaging/unix/build-installer.sh");
    for target in TARGETS.iter().filter(|target| !target.starts_with("windows-")) {
        assert!(setup.contains(&format!(") system={target} ;;")), "the setup can't tell it runs on {target}");
        assert!(build.contains(&format!("    {target}) rust_target=")), "build-installer can't build {target}");
    }
}
