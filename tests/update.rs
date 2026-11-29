/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.168239
+ Revised: 	2026/11/29 20:09:55.771565
*/

//! The updater end to end, in-process, against the fixture release server: the check, the verified download, the
//! install, `--update skip` and the daily notice. One file, so the shared fixture is used whole.

#[path = "support/release_server.rs"]
mod release_server;
#[path = "support/update_run.rs"]
mod support;

use std::fs;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use metadata::app::AutomaticCheck;
use metadata::model::update::target::{VERSION, asset_name, checksum_name, signature_name};
use release_server::Reply;
use support::{Files, OLD_PROGRAM, Place, STRANGER, TARGET, file_path};

const NEW: &str = "99.0.0";
const NEW_PROGRAM: &[u8] = b"the new program, version 99";

fn binary_path() -> String {
    file_path(&asset_name(NEW, TARGET))
}

// ---- the check ----

#[test]
fn a_newer_release_is_reported_as_available() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    let ran = place.run(&["--update", "check"], Vec::new());
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    assert!(ran.out.starts_with("metadata 99.0.0 is available (checked "), "{}", ran.out);
    assert_eq!(place.server.hits(&binary_path()), 0, "a check downloads nothing");
}

#[test]
fn the_running_version_is_up_to_date() {
    let place = Place::new();
    place.publish(VERSION, &Files::genuine(VERSION, NEW_PROGRAM));
    let ran = place.run(&["--update", "check"], Vec::new());
    assert!(ran.out.starts_with(&format!("metadata {VERSION} is up to date")), "{}", ran.out);
}

#[test]
fn a_release_without_a_signature_has_no_build() {
    let place = Place::new();
    place.publish(NEW, &Files { signature: None, ..Files::genuine(NEW, NEW_PROGRAM) });
    let ran = place.run(&["--update", "check"], Vec::new());
    assert_eq!(ran.out, "metadata 99.0.0 is out, but has no build for this system yet.\n");
}

#[test]
fn both_forges_down_report_both_reasons_and_fail() {
    let place = Place::new();
    place.server.route("/github", Reply::status(429));
    place.server.route("/gitlab", Reply::ok("not json"));
    let ran = place.run(&["--update", "check"], Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert_eq!(
        ran.err,
        "error: Couldn't check for updates: GitHub: the server answered 429; GitLab: the answer wasn't JSON.\n"
    );
}

#[test]
fn one_forge_down_is_ignored_and_gitlabs_redirect_is_followed() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    let names =
        [asset_name(NEW, TARGET), checksum_name(&asset_name(NEW, TARGET)), signature_name(&asset_name(NEW, TARGET))];
    place.server.route("/gitlab-release", Reply::ok(place.gitlab_json(NEW, &names)));
    place.server.route(
        "/gitlab",
        Reply { status: 303, location: Some(place.server.url("/gitlab-release")), ..Reply::default() },
    );
    place.server.route("/github", Reply::status(503));
    let ran = place.run(&["--update", "check"], Vec::new());
    assert!(ran.out.starts_with("metadata 99.0.0 is available"), "{} {}", ran.out, ran.err);
    assert_eq!(place.server.hits("/gitlab-release"), 1);
}

#[test]
fn requests_carry_only_the_address_accept_and_user_agent() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    place.run(&["--update", "check"], Vec::new());
    for headers in place.server.headers() {
        for (name, value) in &headers {
            assert!(["host", "accept", "user-agent"].contains(&name.as_str()), "{name}: {value}");
        }
        let agent = headers.iter().find(|(name, _)| name == "user-agent").map(|(_, value)| value.as_str());
        assert_eq!(agent, Some(format!("metadata/{VERSION}").as_str()));
    }
}

#[test]
fn a_build_from_source_asks_nobody() {
    let place = Place::new();
    let vars: Vec<(String, String)> =
        place.vars().into_iter().filter(|(key, _)| key != "METADATA_RELEASE_TARGET").collect();
    let ran = place.run_vars(&["--update", "check"], vars.clone());
    assert_eq!(ran.out, "This copy was built from source. Update it with git pull and a new build.\n");
    let ran = place.run_vars(&["--update", "--yes"], vars);
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(place.server.headers().is_empty(), "nothing was asked");
}

#[test]
fn a_hanging_forge_times_out_and_the_other_still_answers() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    place.server.route("/github", Reply { hang: true, ..Reply::default() });
    let ran = place.run(&["--update", "check"], Vec::new());
    assert!(ran.out.starts_with("metadata 99.0.0 is available"), "{} {}", ran.out, ran.err);
}

// ---- download and install ----

#[test]
fn yes_downloads_verifies_and_replaces_the_program() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    let ran = place.run(&["--update", "--yes"], Vec::new());
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    assert_eq!(ran.out, "metadata 99.0.0 is installed.\n");
    assert_eq!(place.program_bytes(), NEW_PROGRAM);
    assert!(place.leftovers().is_empty(), "{:?}", place.leftovers());
    assert!(ran.err.contains("Downloading metadata 99.0.0… 100 %"), "{}", ran.err);
}

#[test]
fn asking_installs_only_on_yes_and_needs_someone_to_answer() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    let ran = place.run(&["--update"], vec![Some("n")]);
    assert_eq!(ran.questions, ["Update metadata to 99.0.0? [y/N] "]);
    assert_eq!(ran.err, "note: metadata 99.0.0 wasn't installed\n");
    let ran = place.run(&["--update"], vec![None]);
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("run metadata --update --yes"), "{}", ran.err);
    assert_eq!(place.server.hits(&binary_path()), 0, "nothing was downloaded without a yes");
    let ran = place.run(&["--update"], vec![Some("Y")]);
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    assert_eq!(place.program_bytes(), NEW_PROGRAM);
}

/// Publishes `files`, runs `--update --yes` and checks it failed with `message`, leaving the program and no download.
fn refused(files: &Files, message: &str) -> Place {
    let place = Place::new();
    place.publish(NEW, files);
    let ran = place.run(&["--update", "--yes"], Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains(message), "{}", ran.err);
    assert_eq!(place.program_bytes(), OLD_PROGRAM);
    assert!(place.leftovers().is_empty(), "{:?}", place.leftovers());
    place
}

const NOT_SIGNED: &str = "isn't signed with metadata's release key, so it wasn't installed.";

#[test]
fn a_bad_checksum_file_or_signature_is_refused_before_the_program_is_requested() {
    let genuine = Files::genuine(NEW, NEW_PROGRAM);
    let cases = [
        (
            Files { checksum: "not a hash".into(), ..Files::genuine(NEW, NEW_PROGRAM) },
            "its checksum file can't be read",
        ),
        (Files::signed_by(&STRANGER, NEW, NEW_PROGRAM), NOT_SIGNED),
        (
            Files { signature: Files::genuine("98.0.0", NEW_PROGRAM).signature, ..Files::genuine(NEW, NEW_PROGRAM) },
            NOT_SIGNED,
        ),
        (
            Files { signature: Some("untrusted comment: x\nnot base64\n".into()), ..Files::genuine(NEW, NEW_PROGRAM) },
            NOT_SIGNED,
        ),
        (
            Files {
                checksum: Files::genuine(NEW, b"other").checksum,
                signature: genuine.signature.clone(),
                binary: genuine.binary.clone(),
            },
            NOT_SIGNED,
        ),
    ];
    for (files, message) in cases {
        let place = refused(&files, message);
        assert_eq!(place.server.hits(&binary_path()), 0, "{message}");
    }
}

#[test]
fn a_program_that_does_not_match_is_refused_and_deleted() {
    let mut other_bytes = Files::genuine(NEW, NEW_PROGRAM);
    other_bytes.binary = b"something else".to_vec();
    refused(&other_bytes, "didn't match its checksum, so it wasn't installed.");
    // the statement is right for the served bytes, but the first signature covers other bytes
    let served = Files::genuine(NEW, NEW_PROGRAM);
    let mut mixed = Files::genuine(NEW, b"other bytes");
    mixed.binary = served.binary;
    mixed.checksum = served.checksum;
    let comment_right = Files::genuine(NEW, NEW_PROGRAM).signature.expect("a signature");
    let first_wrong = mixed.signature.clone().expect("a signature");
    let lines: Vec<&str> = comment_right.lines().collect();
    let wrong_lines: Vec<&str> = first_wrong.lines().collect();
    mixed.signature = Some(format!("{}\n{}\n{}\n{}\n", lines[0], wrong_lines[1], lines[2], lines[3]));
    refused(&mixed, NOT_SIGNED);
}

#[test]
fn an_oversized_or_truncated_program_is_refused() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    place.server.route(&binary_path(), Reply { declared: Some(300 * 1024 * 1024), ..Reply::ok(NEW_PROGRAM) });
    let ran = place.run(&["--update", "--yes"], Vec::new());
    assert!(ran.err.contains("couldn't be downloaded: the answer was too large"), "{}", ran.err);
    place
        .server
        .route(&binary_path(), Reply { declared: Some(NEW_PROGRAM.len() as u64 + 10), ..Reply::ok(NEW_PROGRAM) });
    let ran = place.run(&["--update", "--yes"], Vec::new());
    assert!(ran.err.contains("couldn't be downloaded"), "{}", ran.err);
    assert!(ran.err.contains("Try again, or download it from http://127.0.0.1"), "{}", ran.err);
    assert_eq!(place.program_bytes(), OLD_PROGRAM);
    assert!(place.leftovers().is_empty(), "{:?}", place.leftovers());
}

#[test]
fn old_leftover_downloads_go_and_young_ones_and_other_files_stay() {
    let place = Place::new();
    place.publish(VERSION, &Files::genuine(VERSION, NEW_PROGRAM));
    fs::create_dir_all(place.downloads()).expect("the folder");
    let old = place.downloads().join("metadata-update-1-0");
    for name in ["metadata-update-1-0", "metadata-update-2-0", "mine.txt"] {
        fs::write(place.downloads().join(name), b"x").expect("written");
    }
    let hour_ago = SystemTime::now() - Duration::from_secs(60 * 60);
    fs::File::options().write(true).open(&old).and_then(|file| file.set_modified(hour_ago)).expect("aged");
    let mine = place.downloads().join("mine.txt");
    fs::File::options().write(true).open(&mine).and_then(|file| file.set_modified(hour_ago)).expect("aged");
    place.run(&["--update", "--yes"], Vec::new());
    let mut left = place.leftovers();
    left.sort();
    assert_eq!(left, ["metadata-update-2-0", "mine.txt"]);
}

// ---- skip ----

#[test]
fn skip_saves_the_version_and_a_newer_one_is_offered_again() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    let ran = place.run(&["--update", "skip"], Vec::new());
    assert!(ran.out.starts_with("metadata 99.0.0 won't be offered again"), "{}", ran.out);
    let settings = fs::read_to_string(place.settings()).expect("saved");
    assert!(settings.contains("skipped_version = \"99.0.0\""), "{settings}");
    let ran = place.run(&["--update", "check"], Vec::new());
    assert!(ran.out.starts_with("metadata 99.0.0 is available; you chose to skip it"), "{}", ran.out);
    place.publish("99.1.0", &Files::genuine("99.1.0", NEW_PROGRAM));
    let ran = place.run(&["--update", "check"], Vec::new());
    assert!(ran.out.starts_with("metadata 99.1.0 is available (checked"), "{}", ran.out);
    let ran = place.run(&["--update", "skip"], Vec::new());
    assert!(ran.out.starts_with("metadata 99.1.0 won't"), "{}", ran.out);
}

// ---- the daily notice ----

fn notice_run(place: &Place, check: AutomaticCheck) -> String {
    let file = place.cache().join("a.py");
    fs::create_dir_all(place.cache()).expect("the folder");
    fs::write(&file, "x = 1\n").expect("written");
    place.run_with(&["-v", &file.display().to_string()], Vec::new(), check).err
}

#[test]
fn in_a_terminal_a_due_check_runs_alongside_and_says_a_release_is_out() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    let err = notice_run(&place, AutomaticCheck::InTerminal);
    assert_eq!(err, "note: metadata 99.0.0 is available: run metadata --update (or metadata --update skip)\n");
    let saved = fs::read_to_string(place.cache().join("last-update-check")).expect("recorded");
    assert!(saved.contains("success = ") && saved.contains("attempt = "), "{saved}");
    let asked = place.server.hits("/github");
    assert_eq!(notice_run(&place, AutomaticCheck::InTerminal), "", "not due again for a day");
    assert_eq!(place.server.hits("/github"), asked);
}

#[test]
fn no_notice_outside_a_terminal_when_turned_off_or_when_skipped() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    assert_eq!(notice_run(&place, AutomaticCheck::Off), "");
    fs::write(place.settings(), "check_automatically = false\n").expect("written");
    assert_eq!(notice_run(&place, AutomaticCheck::InTerminal), "");
    assert!(place.server.headers().is_empty(), "nothing was asked");
    fs::write(place.settings(), "skipped_version = \"99.0.0\"\n").expect("written");
    assert_eq!(notice_run(&place, AutomaticCheck::InTerminal), "");
    assert_eq!(place.server.hits("/github"), 1, "it checked, and stayed quiet about the skipped release");
}

// ---- the rarer paths ----

#[test]
fn skip_with_nothing_new_changes_nothing() {
    let place = Place::new();
    place.publish(VERSION, &Files::genuine(VERSION, NEW_PROGRAM));
    let ran = place.run(&["--update", "skip"], Vec::new());
    assert!(ran.err.starts_with("note: there is no release to skip: metadata"), "{}", ran.err);
    assert!(!place.settings().exists(), "nothing was saved");
}

#[test]
fn a_program_that_cannot_be_replaced_says_where_and_points_at_the_release_page() {
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    fs::remove_file(place.program()).expect("the program is gone");
    let ran = place.run(&["--update", "--yes"], Vec::new());
    assert_eq!(ran.code, ExitCode::FAILURE);
    assert!(ran.err.contains("metadata couldn't replace itself at "), "{}", ran.err);
    assert!(ran.err.contains("Download it from the release page instead: http://127.0.0.1"), "{}", ran.err);
    assert!(place.leftovers().is_empty(), "the download is removed: {:?}", place.leftovers());
}

#[cfg(windows)]
#[test]
fn an_old_download_that_cannot_be_removed_is_named_and_the_update_goes_on() {
    use std::os::windows::fs::OpenOptionsExt;
    let place = Place::new();
    place.publish(NEW, &Files::genuine(NEW, NEW_PROGRAM));
    fs::create_dir_all(place.downloads()).expect("the folder");
    let stuck = place.downloads().join("metadata-update-1-0");
    fs::write(&stuck, b"x").expect("written");
    let hour_ago = SystemTime::now() - Duration::from_secs(60 * 60);
    fs::File::options().write(true).open(&stuck).and_then(|file| file.set_modified(hour_ago)).expect("aged");
    // open with no sharing at all, as another program holding it would: it can't be deleted meanwhile
    let held = fs::File::options().read(true).share_mode(0).open(&stuck).expect("held");
    let ran = place.run(&["--update", "--yes"], Vec::new());
    drop(held);
    assert_eq!(ran.code, ExitCode::SUCCESS, "{}", ran.err);
    assert!(ran.err.contains("note: cannot remove the old download "), "{}", ran.err);
}
