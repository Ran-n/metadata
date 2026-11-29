// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 23:43:15.641460
//+ Revised: 	2026/11/26 23:43:15.641460
// -----------------------------------------------------------------------------

//! Docstring headers (Python), through the public API.

#[path = "support/header.rs"]
mod support;

use metadata::model::text::Text;
use support::{LATER, create, delete, format};

#[test]
fn fields_go_into_an_existing_docstring_with_a_blank_line() {
    let out = create("py", "\"\"\"\nDoes things.\n\"\"\"\nx = 1\n");
    let expected = "#!/usr/bin/env python3\n\"\"\"\nAuthors: A <a@example.com>\nCreated: 2026/01/02 03:04:05.000006\n\
                    Revised: 2026/01/02 03:04:05.000006\n\nDoes things.\n\"\"\"\nx = 1\n";
    assert_eq!(out, expected);
}

#[test]
fn a_docstring_with_text_on_its_first_line_is_opened_up() {
    let out = create("py", "\"\"\"Does things.\n\nMore.\n\"\"\"\n");
    assert!(out.contains("\"\"\"\nAuthors: A"), "{out}");
    assert!(out.contains("Revised: 2026/01/02 03:04:05.000006\n\nDoes things.\n\nMore.\n\"\"\"\n"), "{out}");
}

#[test]
fn a_one_line_docstring_becomes_multi_line() {
    let out = create("py", "\"\"\"Does things.\"\"\"  # note\n");
    assert!(out.ends_with("Revised: 2026/01/02 03:04:05.000006\n\nDoes things.\n\"\"\"  # note\n"), "{out}");
}

#[test]
fn an_empty_docstring_gets_just_the_fields() {
    let out = create("py", "\"\"\"\n\"\"\"\n");
    assert!(out.ends_with("\"\"\"\nAuthors: A <a@example.com>\nCreated: 2026/01/02 03:04:05.000006\nRevised: 2026/01/02 03:04:05.000006\n\"\"\"\n"));
}

#[test]
fn a_docstring_after_comments_is_still_the_module_docstring() {
    let out = create("py", "#!/usr/bin/env python3\n# -*- coding: utf-8 -*-\n\n\"\"\"\nDoc.\n\"\"\"\n");
    assert_eq!(out.matches("\"\"\"").count(), 2, "{out}");
}

#[test]
fn a_raw_or_unclosed_docstring_is_left_alone_and_a_new_one_added() {
    for content in ["r\"\"\"\nDoc.\n\"\"\"\n", "\"\"\"\nnever closed\n"] {
        let out = create("py", content);
        assert!(out.ends_with(&format!("\"\"\"\n\n{content}")), "{out}");
    }
}

#[test]
fn delete_gives_back_the_docstring_it_merged_into() {
    let original = "#!/usr/bin/env python3\n\"\"\"\nDoes things.\n\"\"\"\nx = 1\n";
    assert_eq!(delete("py", &create("py", original)), original);
}

#[test]
fn delete_removes_a_docstring_that_only_held_the_fields() {
    let original = "#!/usr/bin/env python3\nx = 1\n";
    assert_eq!(delete("py", &create("py", original)), original);
}

#[test]
fn delete_of_a_docstring_without_fields_changes_nothing() {
    for content in ["\"\"\"\nDoc.\n\"\"\"\n", "\"\"\"Doc.\"\"\"\n", "x = 1\n"] {
        let mut text = Text::parse(content);
        assert!(!format("py").delete(&mut text), "{content:?}");
    }
}

#[test]
fn docstring_view_and_touch_read_only_the_fields() {
    let mut text = Text::parse(&create("py", "\"\"\"\nRevised by hand: no\n\"\"\"\n"));
    assert_eq!(format("py").view(&text).len(), 3);
    assert!(format("py").touch(&mut text, LATER));
    assert!(text.render().contains(&format!("\nRevised: {LATER}\n")));
    assert!(text.render().contains("\nRevised by hand: no\n"));
}

#[test]
fn docstring_touch_without_a_header_changes_nothing() {
    for content in ["x = 1\n", "\"\"\"\nAuthors: A\n\"\"\"\n", "\"\"\"One line.\"\"\"\n"] {
        let mut text = Text::parse(content);
        assert!(!format("py").touch(&mut text, LATER), "{content:?}");
    }
}
