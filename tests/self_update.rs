/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.235856
+ Revised: 	2026/11/29 20:09:52.023270
*/

//! A copy of the real `metadata` program updates itself: it downloads a signed release from the fixture server and
//! is replaced by it, its old copy gone once it has exited.

#[path = "support/release_server.rs"]
#[expect(dead_code, reason = "this test needs only part of the fixture server")]
mod release_server;
#[path = "support/update_run.rs"]
#[expect(dead_code, reason = "this test needs only the fixture release")]
mod support;

use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use support::{Files, Place};

#[test]
fn a_running_copy_really_replaces_its_own_program() {
    let place = Place::new();
    let new_program = fs::read(env!("CARGO_BIN_EXE_metadata-sign")).expect("another program to install");
    place.publish("99.0.0", &Files::genuine("99.0.0", &new_program));
    let folder = tempfile::tempdir().expect("a folder");
    let copy = folder.path().join(if cfg!(windows) { "metadata.exe" } else { "metadata" });
    fs::copy(env!("CARGO_BIN_EXE_metadata"), &copy).expect("a copy of metadata");
    let mut command = Command::new(&copy);
    command.args(["--update", "--yes"]);
    for (key, value) in place.vars() {
        command.env(key, value);
    }
    command.assert().success().stdout("metadata 99.0.0 is installed.\n");
    assert!(fs::read(&copy).expect("the program is there") == new_program, "the program is the new one");
    let deadline = Instant::now() + Duration::from_secs(20);
    let left = || {
        let entries = fs::read_dir(folder.path()).expect("the folder");
        entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect::<Vec<_>>()
    };
    while left().len() > 1 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(left().len(), 1, "only the new program is left: {:?}", left());
    assert!(place.leftovers().is_empty(), "the download is gone: {:?}", place.leftovers());
}
