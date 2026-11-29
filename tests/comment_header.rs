/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.614887
+ Revised: 	2026/11/29 14:30:02.299620
*/

//! Comment headers (scripts, Rust, Markdown, any other file) and the shebang rules, through the public API.

#[path = "support/header.rs"]
mod support;

use metadata::model::filetype;
use metadata::model::text::Text;
use support::{FIELDS, LATER, create, delete, format};

// file types

#[test]
fn extensions_match_in_any_case_and_unknown_ones_fall_back() {
    assert_eq!(filetype::for_extension(Some("PY")).extensions, ["py", "pyw"]);
    assert_eq!(filetype::for_extension(Some("unknown")), &filetype::FALLBACK);
    assert_eq!(filetype::for_extension(None), &filetype::FALLBACK);
}

// shebangs

#[test]
fn regression_an_existing_shebang_stays_on_line_one() {
    // metadatos put `#! /bin/sh` above `#!/usr/bin/env bash`, so the script ran under sh.
    for (extension, shebang) in [("sh", "#!/usr/bin/env bash"), ("bash", "#!/bin/bash -e"), ("py", "#!/usr/bin/python")]
    {
        let out = create(extension, &format!("{shebang}\nbody\n"));
        assert!(out.starts_with(&format!("{shebang}\n")), "{extension}: {out}");
        assert_eq!(out.matches("#!").count(), 1, "{extension}: {out}");
    }
}

#[test]
fn a_script_without_a_shebang_gets_the_types_default() {
    assert!(create("sh", "echo hi\n").starts_with("#!/bin/sh\n# ---"));
    assert!(create("bash", "echo hi\n").starts_with("#!/bin/bash\n# ---"));
    assert!(create("pyw", "x = 1\n").starts_with("#!/usr/bin/env python3\n\"\"\"\n"));
}

#[test]
fn a_rust_inner_attribute_is_not_a_shebang() {
    let out = create("rs", "#![forbid(unsafe_code)]\n");
    assert!(out.starts_with("/*\n"), "{out}");
    assert!(out.ends_with("\n\n#![forbid(unsafe_code)]\n"), "{out}");
}

#[test]
fn types_without_a_default_shebang_get_none() {
    assert!(create("rs", "fn main() {}\n").starts_with("/*\n"));
    assert!(create("md", "# T\n").starts_with("<!--\n"));
    assert!(create("toml", "a = 1\n").starts_with("# ---"));
}

// comment headers

#[test]
fn create_twice_changes_nothing_the_second_time() {
    for extension in ["sh", "rs", "md", "toml", "py"] {
        let once = create(extension, "#!/bin/sh\nbody\n");
        let mut text = Text::parse(&once);
        assert!(!format(extension).create(&mut text, &FIELDS), "{extension}");
        assert_eq!(text.render(), once, "{extension}");
    }
}

#[test]
fn view_lists_the_field_lines_without_trailing_spaces() {
    let lines = format("rs").view(&Text::parse("//+ Authors: \tA   \n//+ Revised: \tB\ncode\n//+ later\n"));
    assert_eq!(lines, ["//+ Authors: \tA", "//+ Revised: \tB"]);
}

#[test]
fn view_of_a_file_without_a_header_is_empty() {
    for extension in ["sh", "rs", "md", "py"] {
        assert!(format(extension).view(&Text::parse("plain\n")).is_empty(), "{extension}");
        assert!(format(extension).view(&Text::parse("")).is_empty(), "{extension}");
    }
}

#[test]
fn touch_rewrites_only_revised_in_the_types_style() {
    let mut text = Text::parse(&create("md", "x\n"));
    assert!(format("md").touch(&mut text, LATER));
    assert_eq!(format("md").view(&text)[2], format!("+ Revised: \t{LATER}"));
    assert_eq!(format("md").view(&text)[1], format!("+ Created: \t{}", FIELDS.stamp));
    let mut text = Text::parse(&create("sh", "x\n"));
    assert!(format("sh").touch(&mut text, LATER));
    assert_eq!(format("sh").view(&text)[2], format!("#+ Revised: \t{LATER}"));
}

#[test]
fn touch_understands_older_headers_with_extra_spaces() {
    let old = "# -----\n#+  Authors: \tA\n#+  Revised: \told\n# -----\n";
    let mut text = Text::parse(old);
    assert!(format("sh").touch(&mut text, LATER));
    assert!(text.render().contains(&format!("#+ Revised: \t{LATER}\n")));
}

#[test]
fn touch_without_a_revised_line_changes_nothing() {
    for content in ["plain\n", "#+ Authors: \tA\n", ""] {
        let mut text = Text::parse(content);
        assert!(!format("sh").touch(&mut text, LATER), "{content:?}");
        assert_eq!(text.render(), content);
    }
}

#[test]
fn delete_removes_separators_of_any_width_and_the_blank_line() {
    let content = "#!/bin/sh\n# -----\n#+ Authors: \tA\n#+ Revised: \tB\n# ---------\n\necho hi\n";
    assert_eq!(delete("sh", content), "#!/bin/sh\necho hi\n");
}

#[test]
fn delete_keeps_lines_that_only_look_like_separators_elsewhere() {
    assert_eq!(delete("sh", "# --\n#+ Authors: \tA\necho\n"), "# --\necho\n");
}

#[test]
fn delete_without_a_header_changes_nothing() {
    let mut text = Text::parse("# --------\necho\n");
    assert!(!format("sh").delete(&mut text));
    assert_eq!(text.render(), "# --------\necho\n");
}

#[test]
fn a_header_after_an_unterminated_shebang_ends_the_file_with_a_newline() {
    let created = create("sh", "#!/bin/sh");
    assert!(
        created.starts_with(
            "#!/bin/sh
# ---"
        ) && created.ends_with(
            "---
"
        ),
        "{created:?}"
    );
    assert_eq!(
        delete("sh", &created),
        "#!/bin/sh
"
    );
}

#[test]
fn regression_crlf_files_stay_crlf() {
    // metadatos wrote every file with the platform's line breaks: CRLF on Windows, which bash can't run.
    let out = create("sh", "#!/bin/sh\r\necho hi\r\n");
    assert_eq!(out.matches('\n').count(), out.matches("\r\n").count(), "{out:?}");
    let lf = create("sh", "#!/bin/sh\necho hi\n");
    assert!(!lf.contains('\r'));
}
