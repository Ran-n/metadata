/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:29.180255
+ Revised: 	2026/12/24 23:06:58.935770
*/

//! The updater's operating-system side: the HTTP client's limits, swapping the program, download files and the cache
//! folder.

#[path = "support/release_server.rs"]
#[expect(dead_code, reason = "these tests need only part of the fixture server")]
mod release_server;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use metadata::platform::http::{Http, NetError, Scheme};
use metadata::platform::{self, Family, install};
use release_server::{Reply, Server};

fn client(idle: Duration) -> Http {
    Http::new("metadata/test", idle, Scheme::PlainAllowed).expect("a client")
}

#[test]
fn an_answer_longer_than_its_cap_is_refused_whether_declared_or_not() {
    let server = Server::start();
    server.route("/big", Reply::ok(vec![b'x'; 2000]));
    assert_eq!(client(Duration::from_secs(5)).get(&server.url("/big"), "*/*", 1000), Err(NetError::TooLarge));
    assert_eq!(client(Duration::from_secs(5)).get(&server.url("/big"), "*/*", 2000).map(|body| body.len()), Ok(2000));
}

#[test]
fn a_body_that_stops_coming_times_out() {
    let server = Server::start();
    server.route("/stall", Reply { stall: true, declared: Some(10), ..Reply::ok("") });
    assert_eq!(client(Duration::from_secs(1)).get(&server.url("/stall"), "*/*", 100), Err(NetError::TimedOut));
}

#[test]
fn nothing_listening_is_a_failed_connection_and_other_statuses_are_named() {
    let server = Server::start();
    assert_eq!(client(Duration::from_secs(5)).get(&server.url("/missing"), "*/*", 100), Err(NetError::Status(404)));
    let closed = client(Duration::from_secs(5)).get("http://127.0.0.1:9/", "*/*", 100);
    assert_eq!(closed, Err(NetError::Connection));
}

#[test]
fn swapping_in_replaces_the_target_and_keeps_the_old_one_aside() {
    let dir = tempfile::tempdir().expect("a folder");
    let (new, target) = (dir.path().join("new"), dir.path().join("program"));
    fs::write(&new, b"new").expect("written");
    fs::write(&target, b"old").expect("written");
    let old = install::swap_in(&new, &target, &|_| Ok(())).expect("swapped");
    assert_eq!((fs::read(&target).expect("there"), fs::read(&old).expect("aside")), (b"new".to_vec(), b"old".to_vec()));
    install::remove_file(&old).expect("removed");
}

#[test]
fn swapping_in_bytes_writes_them_in_place_of_the_program() {
    let dir = tempfile::tempdir().expect("a folder");
    let target = dir.path().join("program");
    assert!(install::swap_in_bytes(b"new", &target).is_err(), "there is no program to replace");
    assert_eq!(fs::read_dir(dir.path()).expect("the folder").count(), 0, "no copy is left");
    fs::write(&target, b"old").expect("written");
    let old = install::swap_in_bytes(b"new", &target).expect("swapped");
    assert_eq!((fs::read(&target).expect("there"), fs::read(old).expect("aside")), (b"new".to_vec(), b"old".to_vec()));
}

#[test]
fn a_missing_program_is_not_swapped_and_leaves_no_copy_beside_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let new = dir.path().join("new");
    fs::write(&new, b"new").expect("written");
    assert!(install::swap_in(&new, &dir.path().join("program"), &|_| Ok(())).is_err());
    let left: Vec<PathBuf> =
        fs::read_dir(dir.path()).expect("the folder").map(|entry| entry.expect("an entry").path()).collect();
    assert_eq!(left, [new]);
}

#[test]
fn a_copy_that_is_refused_moves_nothing_and_goes_away() {
    let dir = tempfile::tempdir().expect("a folder");
    let (new, target) = (dir.path().join("new"), dir.path().join("program"));
    fs::write(&new, b"new").expect("written");
    fs::write(&target, b"old").expect("written");
    let refuse = |copy: &Path| {
        assert_eq!(fs::read(copy)?, b"new", "the copy is what gets checked");
        Err(io::Error::other("changed"))
    };
    assert_eq!(install::swap_in(&new, &target, &refuse).expect_err("refused").to_string(), "changed");
    assert_eq!(fs::read(&target).expect("there"), b"old");
    assert_eq!(fs::read_dir(dir.path()).expect("the folder").count(), 2);
}

#[test]
fn a_folder_that_takes_files_passes_the_write_test_and_keeps_none() {
    let dir = tempfile::tempdir().expect("a folder");
    install::probe_beside(&dir.path().join("program")).expect("writable");
    assert_eq!(fs::read_dir(dir.path()).expect("the folder").count(), 0);
    let missing = install::probe_beside(&dir.path().join("no").join("program"));
    assert_eq!(missing.expect_err("no folder").kind(), io::ErrorKind::NotFound);
}

#[test]
fn download_files_get_fresh_names_until_none_is_free() {
    let dir = tempfile::tempdir().expect("a folder");
    let (_, first) = install::create_temp(dir.path(), "d-").expect("a file");
    let (_, second) = install::create_temp(dir.path(), "d-").expect("another file");
    assert_ne!(first, second);
    for attempt in 0..100 {
        fs::write(dir.path().join(format!("d-{}-{attempt}", std::process::id())), b"").expect("taken");
    }
    assert!(install::create_temp(dir.path(), "d-").is_err(), "every name is taken");
    let file_in_the_way = dir.path().join("d-0");
    fs::write(&file_in_the_way, b"").expect("a file where a folder would go");
    assert!(install::create_temp(&file_in_the_way.join("sub"), "x-").is_err());
}

#[test]
fn the_cache_folder_follows_the_system() {
    let vars = |pairs: &'static [(&str, &str)]| {
        move |key: &str| pairs.iter().find(|(name, _)| *name == key).map(|(_, value)| (*value).to_owned())
    };
    let windows = platform::cache_dir(vars(&[("LOCALAPPDATA", "C:\\L")]), Family::Windows);
    assert_eq!(windows, Some(PathBuf::from("C:\\L").join("metadata")));
    let xdg = platform::cache_dir(vars(&[("XDG_CACHE_HOME", "/c"), ("HOME", "/h")]), Family::Unix);
    assert_eq!(xdg, Some(PathBuf::from("/c").join("metadata")));
    let home = platform::cache_dir(vars(&[("XDG_CACHE_HOME", " "), ("HOME", "/h")]), Family::Unix);
    assert_eq!(home, Some(PathBuf::from("/h").join(".cache").join("metadata")));
    assert_eq!(platform::cache_dir(vars(&[]), Family::Windows), None);
}

#[test]
fn a_time_of_day_reads_as_hours_and_minutes() {
    let time = platform::local_time_of_day(platform::now_seconds());
    assert!(time.len() == 5 && time.as_bytes()[2] == b':', "{time}");
    assert_eq!(platform::local_time_of_day(u64::MAX), "--:--");
}
