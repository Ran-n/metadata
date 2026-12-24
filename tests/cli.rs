/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:17.156810
+ Revised: 	2026/12/24 19:29:59.230888
*/

//! Runs the real `metadata` binary on real files in a temporary folder, as a user would.

use std::fs;
use std::path::PathBuf;
use std::process::{Command as Process, Stdio};

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::{contains, is_match};
use tempfile::TempDir;

const STAMP: &str = r"\d{4}/\d{2}/\d{2} \d{2}:\d{2}:\d{2}\.\d{6}";

/// The binary with a fixed author, so no test depends on the machine's git identity.
fn metadata() -> Command {
    let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
    command.env("METADATA_AUTHOR", "Alba <alba@example.com>");
    command
}

/// A file `name` holding `bytes` in a fresh folder; the folder lives as long as the returned guard.
fn file(name: &str, bytes: &[u8]) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join(name);
    fs::write(&path, bytes).expect("the test file is written");
    (dir, path)
}

fn read(path: &PathBuf) -> String {
    fs::read_to_string(path).expect("the file is readable")
}

// ---- command line ----

#[test]
fn no_arguments_prints_help_and_succeeds() {
    metadata().assert().success().stdout(contains("Usage: metadata <flag> <file>")).stderr("");
}

#[test]
fn help_flag_prints_help_with_the_file_types() {
    metadata().arg("-h").assert().success().stdout(contains("-c <file>   create a header").and(contains(".md")));
}

#[test]
fn version_flags_print_the_version_and_succeed() {
    let expected = format!("metadata {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["-V", "--version"] {
        metadata().arg(flag).assert().success().stdout(expected.clone()).stderr("");
    }
}

#[test]
fn unknown_flag_fails_with_usage_error() {
    metadata()
        .args(["-x", "a.rs"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(contains("error: unknown flag '-x'").and(contains("Usage:")));
}

#[test]
fn missing_file_argument_fails_with_usage_error() {
    metadata().arg("-m").assert().code(2).stderr(contains("error: '-m' needs a file"));
}

#[test]
fn extra_argument_fails_with_usage_error() {
    metadata().args(["-v", "a.rs", "b.rs"]).assert().code(2).stderr(contains("unexpected argument 'b.rs'"));
}

// ---- each command ----

#[test]
fn create_then_view_shows_three_fields_with_the_time() {
    let (_dir, path) = file("a.rs", b"fn main() {}\n");
    metadata().arg("-c").arg(&path).assert().success().stdout("").stderr("");
    let fields = format!(r"^\+ Authors: \tAlba <alba@example\.com>\n\+ Created: \t{STAMP}\n\+ Revised: \t{STAMP}\n$");
    metadata().arg("-v").arg(&path).assert().success().stdout(is_match(fields).expect("valid regex"));
}

#[test]
fn view_of_a_file_without_a_header_prints_nothing() {
    let (_dir, path) = file("a.sh", b"echo hi\n");
    metadata().arg("-v").arg(&path).assert().success().stdout("").stderr("");
}

#[test]
fn create_on_a_file_with_a_header_leaves_it_and_says_so() {
    let (_dir, path) = file("a.md", b"# T\n");
    metadata().arg("-c").arg(&path).assert().success();
    let once = read(&path);
    metadata().arg("-c").arg(&path).assert().success().stderr(contains("already has a header"));
    assert_eq!(read(&path), once);
}

#[test]
fn modify_changes_only_the_revised_line() {
    let (_dir, path) =
        file("a.py", b"#!/usr/bin/env python3\n\"\"\"\nAuthors: A\nCreated: old\nRevised: old\n\"\"\"\nx = 1\n");
    metadata().arg("-m").arg(&path).assert().success().stdout("").stderr("");
    let out = read(&path);
    assert!(out.contains("\nCreated: old\n"), "{out}");
    assert!(is_match(format!(r"\nRevised: {STAMP}\n")).expect("valid regex").eval(&out), "{out}");
}

#[test]
fn modify_without_a_header_fails_and_leaves_the_file() {
    let (_dir, path) = file("a.sh", b"echo hi\n");
    metadata().arg("-m").arg(&path).assert().code(1).stderr(contains("has no header with a Revised line"));
    assert_eq!(read(&path), "echo hi\n");
}

#[test]
fn delete_after_create_gives_back_the_exact_bytes() {
    let original = b"#!/usr/bin/env bash\r\nset -eu\r\necho hi";
    let (_dir, path) = file("a.sh", original);
    metadata().arg("-c").arg(&path).assert().success();
    metadata().arg("-d").arg(&path).assert().success().stderr("");
    assert_eq!(fs::read(&path).expect("readable"), original);
}

#[test]
fn delete_without_a_header_says_so_and_succeeds() {
    let (_dir, path) = file("a.rs", b"fn main() {}\n");
    metadata().arg("-d").arg(&path).assert().success().stderr(contains("has no header; nothing was deleted"));
}

#[test]
fn unknown_types_get_hash_comments() {
    let (_dir, path) = file("Makefile", b"all:\n");
    metadata().arg("-c").arg(&path).assert().success();
    assert!(read(&path).starts_with("# ---"));
}

// ---- failures ----

#[test]
fn a_missing_file_fails() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("none.rs");
    metadata().arg("-c").arg(&path).assert().code(1).stderr(contains("error: cannot read"));
    assert!(!path.exists(), "create must not make a missing file");
}

#[test]
fn a_file_that_is_not_utf8_fails_and_is_left_unchanged() {
    let (_dir, path) = file("a.sh", b"echo \xff\n");
    metadata().arg("-c").arg(&path).assert().code(1).stderr(contains("is not UTF-8 text"));
    assert_eq!(fs::read(&path).expect("readable"), b"echo \xff\n");
}

#[test]
fn a_folder_fails() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    metadata().arg("-v").arg(dir.path()).assert().code(1).stderr(contains("error: cannot read"));
}

#[test]
fn a_read_only_file_fails_to_write_and_is_left_unchanged() {
    let (_dir, path) = file(
        "a.sh",
        b"echo hi
",
    );
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).expect("the file is made read-only");
    metadata().arg("-c").arg(&path).assert().code(1).stderr(contains("error: cannot write"));
    assert_eq!(
        read(&path),
        "echo hi
"
    );
}

// ---- regressions from metadatos ----

#[test]
fn regression_lf_files_get_no_carriage_returns() {
    // metadatos wrote CRLF on Windows whatever the file used.
    let (_dir, path) = file("a.sh", b"#!/usr/bin/env bash\necho hi\n");
    for flag in ["-c", "-m", "-d"] {
        metadata().arg(flag).arg(&path).assert().success();
        assert!(!fs::read(&path).expect("readable").contains(&b'\r'), "{flag}");
    }
}

#[test]
fn regression_bom_and_missing_final_newline_survive_modify() {
    let (_dir, path) = file("a.rs", "\u{feff}fn main() {}".as_bytes());
    metadata().arg("-c").arg(&path).assert().success();
    metadata().arg("-m").arg(&path).assert().success();
    let out = read(&path);
    assert!(out.starts_with("\u{feff}/*\n"), "{out:?}");
    assert!(out.ends_with("\n\nfn main() {}"), "{out:?}");
}

#[test]
fn regression_a_bash_script_still_runs_after_create() {
    // metadatos put `#! /bin/sh` above the script's own shebang and wrote CRLF, so bash failed on it.
    let (_dir, path) = file("a.sh", b"#!/usr/bin/env bash\n[[ 1 == 1 ]] && echo ok\n");
    metadata().arg("-c").arg(&path).assert().success();
    let script = fs::read(&path).expect("readable");
    assert!(script.starts_with(b"#!/usr/bin/env bash\n# ---"));
    // on Windows, `bash` may be the WSL launcher with no Linux installed, which runs nothing
    let probe = Process::new("bash").args(["-c", "echo probe"]).output();
    if !probe.is_ok_and(|probe| String::from_utf8_lossy(&probe.stdout).trim() == "probe") {
        eprintln!("skipped the bash run: no working bash on PATH");
        return;
    }
    let mut bash = Process::new("bash").arg("-s").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("bash");
    std::io::Write::write_all(&mut bash.stdin.take().expect("stdin is piped"), &script).expect("bash reads the script");
    let output = bash.wait_with_output().expect("bash finishes");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "ok", "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn about_names_the_build_author_company_license_and_links() {
    let out = metadata().arg("--about").assert().success().stderr("").get_output().stdout.clone();
    let out = String::from_utf8(out).expect("text");
    assert!(out.starts_with(&format!("metadata {}: ", env!("CARGO_PKG_VERSION"))), "{out}");
    for expected in [
        "Build      built from source\n",
        "Author     Ran# <ran.hash@proton.me>\n",
        "Publisher  Made by Breren, https://breren.com\n",
        "License    PayBack License (PBL) v2.0: ",
        "docs/third-party-licenses.md\n",
        "Releases   https://github.com/Ran-n/metadata/releases\n",
    ] {
        assert!(out.contains(expected), "{expected:?} in {out}");
    }
}

// ---- the updater's administrator run ----

#[test]
fn the_administrators_run_refuses_a_build_from_source_and_what_is_not_a_download() {
    let (_dir, path) = file("a.rs", b"x\n");
    let run = |target: Option<&str>, args: &[&str]| {
        let mut command = metadata();
        command.env_remove("METADATA_RELEASE_TARGET");
        if let Some(target) = target {
            command.env("METADATA_RELEASE_TARGET", target);
        }
        command.arg("--replace-installed").args(args).assert().code(1).stdout("");
    };
    let path = path.to_str().expect("a path");
    run(None, &[path]);
    run(Some("windows-x86_64"), &[path]);
    run(Some("windows-x86_64"), &[]);
}
