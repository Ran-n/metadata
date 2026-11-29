/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.303144
+ Revised: 	2026/11/29 20:09:52.101011
*/

//! `metadata-sign`, run as a user would: key generation, signing, checking, the built-in keys and asset names. What it
//! writes is checked with an independent minisign implementation too.

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use metadata::model::update::signature::{self, RELEASE_KEYS};
use metadata::model::update::target::{VERSION, asset_name, setup_name};
use predicates::str::contains;

const SECRET_HEX: &str = "0909090909090909090909090909090909090909090909090909090909090909";

fn sign_tool() -> Command {
    Command::cargo_bin("metadata-sign").expect("the metadata-sign binary is built")
}

fn test_key() -> String {
    let secret = signature::parse_secret(SECRET_HEX).expect("a key");
    signature::hex(&signature::public_of(&secret))
}

/// A release file of this version holding `bytes`, in a fresh folder.
fn release_file(dir: &Path, bytes: &[u8]) -> String {
    let path = dir.join(asset_name(VERSION, "linux-x86_64"));
    fs::write(&path, bytes).expect("written");
    path.display().to_string()
}

#[test]
fn keygen_writes_a_new_key_prints_its_public_key_and_never_overwrites() {
    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("release.key");
    let made = sign_tool().arg("keygen").arg(&file).assert().success().get_output().stdout.clone();
    let printed = String::from_utf8(made).expect("text");
    let saved = fs::read_to_string(&file).expect("the key file");
    assert_eq!(saved.len(), 65, "64 hex characters and a newline");
    let public = signature::public_of(&signature::parse_secret(&saved).expect("a key"));
    assert_eq!(printed, format!("{}\n{}\n", signature::hex(&public), signature::minisign_public(&public)));
    sign_tool().arg("keygen").arg(&file).assert().failure().stderr(contains("cannot write"));
    assert_eq!(fs::read_to_string(&file).expect("still there"), saved);
}

#[test]
fn public_reads_a_file_or_a_piped_key_with_whitespace_around_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("k");
    fs::write(&file, format!("{SECRET_HEX}\r\n")).expect("written");
    let expected = format!("{}\n", test_key());
    sign_tool().arg("public").arg(&file).assert().success().stdout(contains(expected.clone()));
    sign_tool()
        .args(["public", "-"])
        .write_stdin(format!("  {SECRET_HEX}\n"))
        .assert()
        .success()
        .stdout(contains(expected));
    sign_tool().args(["public", "-"]).write_stdin("not a key").assert().failure().stderr(contains("neither 64 hex"));
}

#[test]
fn signed_files_verify_and_a_changed_file_does_not() {
    let dir = tempfile::tempdir().expect("a folder");
    let asset = release_file(dir.path(), b"program bytes");
    sign_tool()
        .args(["sign", "-", &asset])
        .write_stdin(SECRET_HEX)
        .assert()
        .success()
        .stdout(format!("signed {asset}\n"));
    let verify = || {
        let mut command = sign_tool();
        command.args(["verify", &asset]).env("METADATA_UPDATE_KEY", test_key());
        command
    };
    verify().assert().success().stdout(format!("{asset}: good signature\n"));
    fs::write(&asset, b"program bytes, changed").expect("changed");
    verify().assert().failure().stdout(contains("the signature is for another version or file"));
    sign_tool().args(["verify", &asset]).assert().failure().stdout(contains("isn't made by a release key"));
}

#[test]
fn only_files_of_this_version_are_signed() {
    let dir = tempfile::tempdir().expect("a folder");
    let good = release_file(dir.path(), b"x");
    let wrong = dir.path().join("metadata-0.0.1-linux-x86_64-portable");
    fs::write(&wrong, b"x").expect("written");
    sign_tool()
        .args(["sign", "-", &good, &wrong.display().to_string()])
        .write_stdin(SECRET_HEX)
        .assert()
        .failure()
        .stderr(contains("isn't a file of this version"));
    assert!(!Path::new(&format!("{good}.minisig")).exists(), "nothing is signed when one name is wrong");
}

#[test]
fn an_independent_minisign_verifier_accepts_what_the_tool_writes() {
    let dir = tempfile::tempdir().expect("a folder");
    let asset = release_file(dir.path(), b"checked by someone else");
    sign_tool().args(["sign", "-", &asset]).write_stdin(SECRET_HEX).assert().success();
    let secret = signature::parse_secret(SECRET_HEX).expect("a key");
    let public = minisign_verify::PublicKey::from_base64(&signature::minisign_public(&signature::public_of(&secret)))
        .expect("the minisign form reads");
    let text = fs::read_to_string(format!("{asset}.minisig")).expect("the signature");
    let parsed = minisign_verify::Signature::decode(&text).expect("the signature reads");
    public.verify(b"checked by someone else", &parsed, false).expect("the signature holds");
    assert!(public.verify(b"other bytes", &parsed, false).is_err());
}

#[test]
fn keys_prints_the_built_in_keys_and_the_readme_publishes_them() {
    let printed = sign_tool().arg("keys").assert().success().get_output().stdout.clone();
    let printed = String::from_utf8(printed).expect("text");
    let keys: Vec<String> = RELEASE_KEYS
        .iter()
        .map(|key| signature::minisign_public(&signature::parse_public(key).expect("a built-in key")))
        .collect();
    assert_eq!(printed, format!("{}\n{}\n", keys[0], keys[1]));
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).expect("the README");
    for key in &keys {
        assert!(readme.contains(key.as_str()), "the README publishes {key}");
    }
}

#[test]
fn asset_name_prints_this_versions_file_for_a_target() {
    let expected = format!("{}\n", asset_name(VERSION, "windows-x86_64"));
    sign_tool().args(["asset-name", "windows-x86_64"]).assert().success().stdout(expected);
    let setup = format!(
        "{}
",
        setup_name(VERSION, "linux-aarch64")
    );
    sign_tool().args(["asset-name", "linux-aarch64", "setup"]).assert().success().stdout(setup);
    sign_tool().args(["asset-name", "plan9-mips"]).assert().failure().stderr(contains("isn't a release target"));
}

#[test]
fn a_wrong_command_line_shows_the_usage() {
    for args in [&[][..], &["sign", "-"][..], &["verify"][..], &["nope"][..], &["asset-name", "linux-x86_64", "x"][..]]
    {
        sign_tool().args(args).assert().code(2).stderr(contains("Usage: metadata-sign keygen"));
    }
}
