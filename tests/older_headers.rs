/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 14:30:02.070165
+ Revised: 	2026/11/29 14:31:22.743558
*/

//! Headers in an older shape (metadatos' `//` and `[//]: #` lines, and the `#` lines it gave every type it didn't
//! know): read as they are, and rewritten in the type's current shape on the first update.

#[path = "support/header.rs"]
#[expect(dead_code, reason = "the support is shared by the header tests, and these update headers without -c or -d")]
mod support;

use metadata::model::text::Text;
use support::{FIELDS, LATER, format};

#[test]
fn a_header_in_an_older_shape_is_read_as_it_is() {
    let old = "// ----\n//+ Authors: \tA <a@x>\n//+ Created: \tc\n//+ Revised: \told\n// ----\n\nfn main() {}\n";
    let text = Text::parse(old);
    assert_eq!(format("rs").view(&text), ["//+ Authors: \tA <a@x>", "//+ Created: \tc", "//+ Revised: \told"]);
    assert_eq!(format("rs").value(&text, "Created").as_deref(), Some("c"));
    let current = Text::parse("/*\n+ Authors: \tA\n+ Created: \tnew\n*/\n");
    assert_eq!(format("rs").value(&current, "Created").as_deref(), Some("new"));
    assert_eq!(format("py").value(&Text::parse("\"\"\"\nCreated: py\n\"\"\"\n"), "Created").as_deref(), Some("py"));
    let mut again = Text::parse(old);
    assert!(!format("rs").create(&mut again, &FIELDS), "it already has a header");
    assert_eq!(again.render(), old, "viewing or creating never rewrites it");
    let mut deleted = Text::parse(old);
    assert!(format("rs").delete(&mut deleted));
    assert_eq!(deleted.render(), "fn main() {}\n");
}

#[test]
fn the_first_update_rewrites_an_older_header_in_the_current_shape() {
    let cases = [
        (
            "rs",
            "// ----\n//+ Authors: \tA <a@x>\n//+ Created: \tc\n//+ Revised: \told\n// ----\n\nfn main() {}\n",
            "/*",
            "*/",
            "fn main() {}\n",
        ),
        (
            "md",
            "[//]: # ( --- )\n[//]: # (+ Authors: \tA <a@x> )\n[//]: # (+ Created: \tc )\n[//]: # (+ Revised: \told )\n[//]: # ( --- )\n\n# T\n",
            "<!--",
            "-->",
            "# T\n",
        ),
        (
            "js",
            "# ----\n#+ Authors: \tA <a@x>\n#+ Created: \tc\n#+ Revised: \told\n# ----\n\nlet a = 1;\n",
            "/*",
            "*/",
            "let a = 1;\n",
        ),
        (
            "html",
            "# ----\n#+ Authors: \tA <a@x>\n#+ Created: \tc\n#+ Revised: \told\n# ----\n\n<p></p>\n",
            "<!--",
            "-->",
            "<p></p>\n",
        ),
    ];
    for (extension, old, open, close, body) in cases {
        let mut text = Text::parse(old);
        assert!(format(extension).touch(&mut text, LATER), "{extension}");
        let expected = format!("{open}\n+ Authors: \tA <a@x>\n+ Created: \tc\n+ Revised: \t{LATER}\n{close}\n\n{body}");
        assert_eq!(text.render(), expected, "{extension}");
        assert!(format(extension).add_author(&mut text, "B <b@x>"), "{extension}");
        assert!(text.render().contains("\n+ Authors: \tA <a@x>, B <b@x>\n"), "{extension}");
    }
}

#[test]
fn an_upgraded_header_goes_below_a_first_line_that_must_stay_first() {
    // metadatos put its `#` header above `@echo off`, so every comment line was echoed.
    let old = "# ---\n#+ Authors: \tA\n#+ Created: \tc\n#+ Revised: \told\n# ---\n\n@echo off\necho hi\n";
    let mut text = Text::parse(old);
    assert!(format("bat").touch(&mut text, LATER));
    assert!(text.render().starts_with("@echo off\n:: ---"), "{}", text.render());
}

#[test]
fn an_older_header_without_created_takes_its_revised_as_created() {
    let mut text = Text::parse("//+ Authors: \tA\n//+ Revised: \tr\n\nfn main() {}\n");
    assert!(format("rs").touch(&mut text, LATER));
    assert!(text.render().contains("\n+ Created: \tr\n"), "{}", text.render());
    let mut text = Text::parse("//+ Authors: \tA\n\nfn main() {}\n");
    assert!(!format("rs").touch(&mut text, LATER), "no Revised to update, so -m fails as before");
    assert!(format("rs").add_author(&mut text, "B"), "adding an author upgrades it too");
    assert!(text.render().starts_with("/*\n+ Authors: \tA, B\n+ Created: \t\n"), "{}", text.render());
}
