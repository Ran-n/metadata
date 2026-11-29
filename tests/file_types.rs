/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 02:51:34.533139
+ Revised: 	2026/11/29 20:31:52.159543
*/

//! The file types beyond metadatos's: each comment style, the first lines that stay on top, markup separators
//! without `--`, and JSON refused.

#[path = "support/header.rs"]
mod support;

use std::fs;

use assert_cmd::Command;
use metadata::model::filetype::{self, Style};
use metadata::model::header;
use metadata::model::text::Text;
use predicates::str::contains;
use support::{FIELDS, LATER, create, delete, format};

/// The header block comments get: the opener, a line per field and the closer, then a blank line.
fn block(open: &str, close: &str) -> String {
    let stamp = FIELDS.stamp;
    format!("{open}\n+ Authors: \t{}\n+ Created: \t{stamp}\n+ Revised: \t{stamp}\n{close}\n\n", FIELDS.author)
}

#[test]
fn a_language_with_block_comments_gets_one_block() {
    let cases = [
        ("rs", "/*", "*/"),
        ("c", "/*", "*/"),
        ("ts", "/*", "*/"),
        ("go", "/*", "*/"),
        ("css", "/*", "*/"),
        ("sql", "/*", "*/"),
        ("md", "<!--", "-->"),
        ("html", "<!--", "-->"),
        ("ps1", "<#", "#>"),
        ("lua", "--[[", "]]"),
        ("hs", "{-", "-}"),
        ("jl", "#=", "=#"),
        ("nim", "#[", "]#"),
        ("rkt", "#|", "|#"),
    ];
    for (extension, open, close) in cases {
        assert_eq!(create(extension, "body\n"), format!("{}body\n", block(open, close)), "{extension}");
    }
}

#[test]
fn a_language_with_only_line_comments_gets_a_block_of_them() {
    for (extension, open) in
        [("ini", ";"), ("iss", ";"), ("tex", "%"), ("bat", "::"), ("vim", "\""), ("vb", "'"), ("yaml", "#")]
    {
        let out = create(extension, "body\n");
        assert!(out.starts_with(&format!("{open} ---")), "{extension}: {out}");
        assert!(out.contains(&format!("\n{open}+ Authors: \t{}\n", FIELDS.author)), "{extension}: {out}");
        assert!(out.ends_with("\n\nbody\n"), "{extension}: {out}");
    }
}

#[test]
fn a_block_needs_its_opener_fields_and_closer_together() {
    for not_a_header in
        ["/*\n + Authors: \tA\nfn x() {}\n", " + Authors: \tA\n */\n", "/*\n */\n", "/*\n + Note: \tA\n */\n"]
    {
        let mut text = Text::parse(not_a_header);
        assert!(format("c").view(&text).is_empty(), "{not_a_header:?}");
        assert!(!format("c").touch(&mut text, LATER) && !format("c").add_author(&mut text, "B"), "{not_a_header:?}");
        assert!(!format("c").delete(&mut text), "{not_a_header:?}");
    }
    let mut text = Text::parse(&create("c", "x\n"));
    assert!(!format("c").add_author(&mut text, FIELDS.author), "already listed");
    let indented = "  /*\n + Authors: \tA\n  */\n";
    assert_eq!(format("rs").view(&Text::parse(indented)), [" + Authors: \tA"]);
}

#[test]
fn every_extension_belongs_to_one_type_and_reads_in_any_case() {
    let all: Vec<&str> = filetype::KNOWN.iter().flat_map(|known| known.extensions.iter().copied()).collect();
    for extension in &all {
        assert_eq!(all.iter().filter(|other| other == &extension).count(), 1, "{extension}");
        assert_eq!(extension.to_lowercase(), *extension);
        let upper = extension.to_uppercase();
        assert!(filetype::for_extension(Some(&upper)).extensions.contains(extension), "{upper}");
    }
}

#[test]
fn a_markup_comment_holds_no_double_dash_inside() {
    for extension in ["xml", "html", "svg", "vue", "md"] {
        let out = create(extension, "<root/>\n");
        let inside = out.strip_prefix("<!--").and_then(|rest| rest.split_once("-->")).expect("one comment").0;
        assert!(!inside.contains("--"), "{extension}: {out}");
    }
}

#[test]
fn a_first_line_the_format_needs_first_stays_there() {
    let cases = [
        ("xml", "<?xml version=\"1.0\" encoding=\"utf-8\"?>"),
        ("svg", "<?XML version=\"1.0\"?>"),
        ("php", "<?php"),
        ("css", "@charset \"utf-8\";"),
        ("bat", "@echo off"),
        ("cmd", "@ECHO OFF"),
    ];
    for (extension, first) in cases {
        let original = format!("{first}\nbody\n");
        let out = create(extension, &original);
        assert!(out.starts_with(&format!("{first}\n")), "{extension}: {out}");
        let authors = out.lines().position(|line| line.contains("+ Authors:"));
        assert!(authors.is_some_and(|line| line <= 2), "{extension}: {out}");
        assert_eq!(delete(extension, &out), original, "{extension}");
    }
}

#[test]
fn without_its_first_line_the_header_goes_on_top() {
    for (extension, body) in [("xml", "<root/>\n"), ("php", "<p>hi</p>\n"), ("bat", "echo hi\n")] {
        let out = create(extension, body);
        assert!(out.lines().nth(1).is_some_and(|line| line.contains("+ Authors:")), "{extension}: {out}");
        assert!(!out.starts_with(body), "{extension}: {out}");
    }
}

#[test]
fn modify_and_delete_work_on_every_new_style() {
    for extension in
        ["rs", "md", "c", "css", "html", "sql", "lua", "hs", "ps1", "ini", "tex", "bat", "vim", "vb", "pyi"]
    {
        let original = "body\n";
        let mut text = Text::parse(&create(extension, original));
        assert!(format(extension).touch(&mut text, LATER), "{extension}");
        assert!(format(extension).view(&text).iter().any(|line| line.contains(LATER)), "{extension}");
        assert_eq!(delete(extension, &text.render()), original, "{extension}");
    }
}

#[test]
fn a_python_stub_gets_a_docstring_and_no_shebang() {
    let out = create("pyi", "def f() -> int: ...\n");
    assert!(out.starts_with("\"\"\"\nAuthors: "), "{out}");
}

#[test]
fn json_has_no_format_to_hold_a_header() {
    let json = filetype::for_extension(Some("json"));
    assert_eq!(json.style, Style::Uncommented);
    assert!(header::format_for(json).is_none());
    assert!(header::format_for(filetype::for_extension(Some("jsonc"))).is_some(), "JSON with comments has them");
}

#[test]
fn every_flag_refuses_a_json_file_and_leaves_it_alone() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let file = dir.path().join("data.json");
    fs::write(&file, "{\"a\": 1}\n").expect("written");
    for flag in ["-v", "-c", "-m", "-d"] {
        let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
        command.env("METADATA_AUTHOR", "A <a@example.com>").env("METADATA_CONFIG", dir.path().join("config.toml"));
        command
            .arg(flag)
            .arg(&file)
            .assert()
            .code(1)
            .stderr(contains("can't hold a header: its format has no comments"));
    }
    assert_eq!(fs::read_to_string(&file).expect("read"), "{\"a\": 1}\n");
}
