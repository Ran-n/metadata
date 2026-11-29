// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 23:43:15.587850
//+ Revised: 	2026/11/29 02:51:35.145086
// -----------------------------------------------------------------------------

//! Invariants over generated files: text round-trips, and create → delete gives back the original file.

use metadata::model::author;
use metadata::model::filetype;
use metadata::model::header::{self, Fields};
use metadata::model::text::Text;
use proptest::prelude::*;

const FIELDS: Fields<'static> = Fields { author: "A <a@example.com>", stamp: "2026/01/02 03:04:05.000006" };

/// A file body: plain lines (never a header, a shebang or a docstring), each ended by LF or CRLF, the last one
/// maybe not ended at all.
fn body() -> impl Strategy<Value = String> {
    let line = ("[a-z =(){};]{0,20}", prop_oneof![Just("\n"), Just("\r\n")]);
    (prop::collection::vec(line, 0..8), any::<bool>()).prop_map(|(lines, final_break)| {
        let mut out: String = lines.iter().map(|(text, end)| format!("{text}{end}")).collect();
        if !final_break && out.ends_with('\n') {
            out.truncate(out.trim_end_matches(['\r', '\n']).len());
        }
        out
    })
}

fn extension() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "py", "pyw", "pyi", "sh", "bash", "rs", "md", "toml", "css", "html", "xml", "sql", "ini", "tex", "bat", "vim",
        "vb", "php",
    ])
}

proptest! {
    #[test]
    fn an_author_split_then_joined_is_unchanged(name in "[A-Za-z][A-Za-z .#]{0,15}", email in "([a-z.]{1,8}@[a-z]{1,8})?") {
        let author = author::joined(&name, &email);
        let (name, email) = author::split(&author);
        prop_assert_eq!(author::joined(name, email.unwrap_or_default()), author);
    }

    #[test]
    fn parse_then_render_is_the_identity(content in "\u{feff}?[a-z\r\n]{0,40}") {
        prop_assert_eq!(Text::parse(&content).render(), content);
    }

    #[test]
    fn create_then_delete_gives_back_a_file_with_a_shebang(ext in extension(), body in body(), bom in any::<bool>()) {
        let original = format!("{}#!/usr/bin/env tool\n{body}", if bom { "\u{feff}" } else { "" });
        let format = header::format_for(filetype::for_extension(Some(ext))).expect("a format with comments");
        let mut text = Text::parse(&original);
        prop_assert!(format.create(&mut text, &FIELDS));
        prop_assert_eq!(format.view(&text).len(), 3);
        prop_assert!(format.delete(&mut text));
        prop_assert_eq!(text.render(), original);
    }

    #[test]
    fn create_then_delete_gives_back_a_file_of_a_type_without_a_default_shebang(
        ext in prop::sample::select(vec!["rs", "md", "toml"]), body in body()
    ) {
        let format = header::format_for(filetype::for_extension(Some(ext))).expect("a format with comments");
        let mut text = Text::parse(&body);
        prop_assert!(format.create(&mut text, &FIELDS));
        prop_assert!(format.delete(&mut text));
        prop_assert_eq!(text.render(), body);
    }

    #[test]
    fn create_keeps_the_files_own_line_breaks(ext in extension(), body in body()) {
        let format = header::format_for(filetype::for_extension(Some(ext))).expect("a format with comments");
        let mut text = Text::parse(&body);
        prop_assert!(format.create(&mut text, &FIELDS));
        let out = text.render();
        let crlf_body = body.contains("\r\n") && body.find('\n') == body.find("\r\n").map(|i| i + 1);
        let bare_lf = out.matches('\n').count() - out.matches("\r\n").count();
        if crlf_body {
            // the header's lines use the body's first break, CRLF; any LF in the output came from the body
            prop_assert_eq!(bare_lf, body.matches('\n').count() - body.matches("\r\n").count());
        } else {
            prop_assert_eq!(out.matches("\r\n").count(), body.matches("\r\n").count());
        }
        prop_assert!(out.ends_with(&body));
    }

    #[test]
    fn touch_changes_one_line_and_nothing_else(ext in extension(), body in body()) {
        let format = header::format_for(filetype::for_extension(Some(ext))).expect("a format with comments");
        let mut text = Text::parse(&body);
        format.create(&mut text, &FIELDS);
        let before = text.render();
        prop_assert!(format.touch(&mut text, "2030/12/31 23:59:59.999999"));
        let after = text.render();
        prop_assert_eq!(before.lines().count(), after.lines().count());
        let changed = before.lines().zip(after.lines()).filter(|(old, new)| old != new).count();
        prop_assert_eq!(changed, 1);
    }
}
