/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 19:51:07.751802
+ Revised: 	2026/11/29 14:30:02.275304
*/

//! `-m` adds whoever edits a file to its Authors line, once: the list rule, both header formats, and the binary.

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use metadata::model::filetype;
use metadata::model::header::{self, Format, add_to_list};
use metadata::model::text::Text;
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::TempDir;

fn format(extension: &str) -> Box<dyn Format> {
    header::format_for(filetype::for_extension(Some(extension))).expect("a format with comments")
}

/// `content` after adding `author`, or `None` when nothing changed.
fn added(extension: &str, content: &str, author: &str) -> Option<String> {
    let mut text = Text::parse(content);
    format(extension).add_author(&mut text, author).then(|| text.render())
}

// ---- the list ----

#[test]
fn a_new_author_goes_at_the_end() {
    assert_eq!(
        add_to_list("Ran# <r@example.com>", "Lago <l@example.com>").as_deref(),
        Some("Ran# <r@example.com>, Lago <l@example.com>")
    );
    assert_eq!(add_to_list("  ", " Lago ").as_deref(), Some("Lago"));
}

#[test]
fn the_same_email_is_the_same_person_whatever_the_name() {
    assert_eq!(add_to_list("Ran# <R@Example.com>, Lago <l@example.com>", "Ran <r@example.com>"), None);
}

#[test]
fn without_emails_the_whole_entry_is_compared() {
    assert_eq!(add_to_list("Ran#, Lago", "lago"), None);
    assert_eq!(add_to_list("Ran# <r@example.com>", "Ran#").as_deref(), Some("Ran# <r@example.com>, Ran#"));
}

// ---- the formats ----

#[test]
fn comment_headers_get_the_author_in_their_own_style() {
    let md = "<!--\n+ Authors: \tA <a@x>\n+ Revised: \tr\n-->\n\n# T\n";
    let out = added("md", md, "B <b@x>").expect("added");
    assert_eq!(out, "<!--\n+ Authors: \tA <a@x>, B <b@x>\n+ Revised: \tr\n-->\n\n# T\n");
    let sh = "# ---\n#+ Authors: \tA <a@x>\n#+ Revised: \tr\n# ---\n\necho\n";
    let out = added("sh", sh, "B <b@x>").expect("added");
    assert_eq!(out, "# ---\n#+ Authors: \tA <a@x>, B <b@x>\n#+ Revised: \tr\n# ---\n\necho\n");
}

#[test]
fn older_headers_with_extra_spaces_are_understood() {
    let out = added("sh", "#+  Authors: \tA\n#+  Revised: \tr\n", "B").expect("added");
    assert!(out.starts_with("#+ Authors: \tA, B\n"), "{out}");
}

#[test]
fn docstring_headers_get_the_author_too() {
    let py = "\"\"\"\nAuthors: A <a@x>\nRevised: r\n\nDoes things.\n\"\"\"\n";
    let out = added("py", py, "B <b@x>").expect("added");
    assert!(out.contains("\nAuthors: A <a@x>, B <b@x>\nRevised: r\n"), "{out}");
}

#[test]
fn an_author_already_listed_changes_nothing() {
    assert_eq!(added("rs", "//+ Authors: \tA <a@x>\n", "Other name <a@x>"), None);
    assert_eq!(added("py", "\"\"\"\nAuthors: A <a@x>\n\"\"\"\n", "A <a@x>"), None);
}

#[test]
fn without_an_authors_field_nothing_changes() {
    assert_eq!(added("sh", "#+ Revised: \tr\n", "B"), None);
    assert_eq!(added("py", "\"\"\"\nRevised: r\n\"\"\"\n", "B"), None);
    assert_eq!(added("sh", "echo hi\n", "B"), None);
    assert_eq!(added("py", "x = 1\n", "B"), None);
}

// ---- the binary ----

const HEADED: &str =
    "#!/bin/sh\n# ---\n#+ Authors: \tRan# <r@example.com>\n#+ Created: \tc\n#+ Revised: \tr\n# ---\n\necho hi\n";

fn file(content: &str) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("a.sh");
    fs::write(&path, content).expect("written");
    (dir, path)
}

fn metadata(dir: &TempDir) -> Command {
    let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
    command.env_remove("METADATA_AUTHOR").env("METADATA_CONFIG", dir.path().join("config.toml"));
    command
}

#[test]
fn modify_by_someone_new_adds_them_to_authors() {
    let (dir, path) = file(HEADED);
    metadata(&dir).env("METADATA_AUTHOR", "Lago <l@example.com>").arg("-m").arg(&path).assert().success().stderr("");
    let out = fs::read_to_string(&path).expect("readable");
    assert!(out.contains("#+ Authors: \tRan# <r@example.com>, Lago <l@example.com>\n"), "{out}");
    assert!(!out.contains("#+ Revised: \tr\n"), "Revised was updated too");
}

#[test]
fn modify_by_a_listed_author_only_updates_revised() {
    let (dir, path) = file(HEADED);
    metadata(&dir).env("METADATA_AUTHOR", "Ran <r@example.com>").arg("-m").arg(&path).assert().success();
    let out = fs::read_to_string(&path).expect("readable");
    assert!(out.contains("#+ Authors: \tRan# <r@example.com>\n"), "{out}");
}

#[test]
fn modify_with_no_author_set_still_updates_revised_and_says_so() {
    let (dir, path) = file(HEADED);
    let note = contains("note: no author is set, so Authors in").and(contains("was left as it was"));
    metadata(&dir).arg("-m").arg(&path).assert().success().stderr(note);
    let out = fs::read_to_string(&path).expect("readable");
    assert!(out.contains("#+ Authors: \tRan# <r@example.com>\n") && !out.contains("#+ Revised: \tr\n"), "{out}");
}

#[test]
fn modify_with_broken_settings_fails_and_leaves_the_file() {
    let (dir, path) = file(HEADED);
    fs::write(dir.path().join("config.toml"), "author = broken\n").expect("written");
    metadata(&dir).arg("-m").arg(&path).assert().code(1).stderr(contains("should read author"));
    assert_eq!(fs::read_to_string(&path).expect("readable"), HEADED);
}
