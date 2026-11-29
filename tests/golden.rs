/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.536333
+ Revised: 	2026/11/29 14:30:02.323298
*/

//! Pins the header format: `-c` on each file type gives exactly the checked-in file in `tests/golden/`.
//!
//! `create.toml` and `create.py` were written by the original Python metadatos with its clock fixed at the same
//! stamp, so these tests prove the rewrite writes the same bytes. `metadatos.rs` and `metadatos.md` are its Rust and
//! Markdown headers, which new headers no longer use (they are block comments now, as in `create.rs` and
//! `create.md`) but which are still read, updated and deleted. `create.sh` (a file's own shebang kept) and
//! `merged.py` (fields put into an existing docstring) are the rewrite's own behaviour.

use std::fs;
use std::path::Path;

use metadata::model::filetype;
use metadata::model::header::{self, Fields};
use metadata::model::text::Text;

const FIELDS: Fields<'static> = Fields { author: "Ran# <ran.hash@proton.me>", stamp: "2026/01/02 03:04:05.000006" };

/// Each golden file and the body it was created from.
const CASES: [(&str, &str); 6] = [
    ("create.rs", "fn main() {\n    println!(\"hi\");\n}\n"),
    ("create.md", "# Title\n\nText.\n"),
    ("create.toml", "key = 1\n"),
    ("create.py", "print(\"hi\")\n"),
    ("create.sh", "#!/usr/bin/env bash\necho hi\n"),
    ("merged.py", "#!/usr/bin/env python3\n\"\"\"\nWhat this module does.\n\"\"\"\n\nimport sys\n"),
];

/// Headers metadatos wrote in a shape new headers no longer take, and the body under each.
const OLDER: [(&str, &str); 2] =
    [("metadatos.rs", "fn main() {\n    println!(\"hi\");\n}\n"), ("metadatos.md", "# Title\n\nText.\n")];

fn every_golden_file() -> impl Iterator<Item = (&'static str, &'static str)> {
    CASES.into_iter().chain(OLDER)
}

fn golden(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name);
    fs::read_to_string(&path).expect("golden file is readable")
}

fn format_of(name: &str) -> Box<dyn header::Format> {
    header::format_for(filetype::for_extension(Path::new(name).extension().and_then(|ext| ext.to_str())))
        .expect("a format with comments")
}

#[test]
fn create_writes_exactly_the_golden_file() {
    for (name, body) in CASES {
        let mut text = Text::parse(body);
        assert!(format_of(name).create(&mut text, &FIELDS), "{name}");
        assert_eq!(text.render(), golden(name), "{name}");
    }
}

#[test]
fn every_golden_file_shows_its_three_fields() {
    for (name, _) in every_golden_file() {
        let lines = format_of(name).view(&Text::parse(&golden(name)));
        assert_eq!(lines.len(), 3, "{name}: {lines:?}");
        assert!(lines[0].contains("Authors:") && lines[0].contains(FIELDS.author), "{name}");
        assert!(lines[1].contains("Created:") && lines[2].contains("Revised:"), "{name}");
    }
}

#[test]
fn delete_on_a_golden_file_gives_back_its_body() {
    for (name, body) in every_golden_file() {
        let mut text = Text::parse(&golden(name));
        assert!(format_of(name).delete(&mut text), "{name}");
        let expected = if name == "create.py" { format!("#!/usr/bin/env python3\n{body}") } else { body.to_owned() };
        assert_eq!(text.render(), expected, "{name}");
    }
}

#[test]
fn touch_on_a_header_metadatos_wrote_in_an_older_shape_gives_the_current_one() {
    for (older, current) in [("metadatos.rs", "create.rs"), ("metadatos.md", "create.md")] {
        let mut text = Text::parse(&golden(older));
        assert!(format_of(older).touch(&mut text, FIELDS.stamp), "{older}");
        assert_eq!(text.render(), golden(current), "{older}");
    }
}

#[test]
fn touch_on_a_golden_file_changes_only_the_revised_line() {
    for (name, _) in CASES {
        let before = golden(name);
        let mut text = Text::parse(&before);
        assert!(format_of(name).touch(&mut text, "2030/12/31 23:59:59.999999"), "{name}");
        let after = text.render();
        let changed: Vec<(&str, &str)> = before.lines().zip(after.lines()).filter(|(old, new)| old != new).collect();
        assert_eq!(changed.len(), 1, "{name}: {changed:?}");
        assert!(changed[0].1.contains("Revised:") && changed[0].1.contains("2030/12/31 23:59:59.999999"), "{name}");
        assert_eq!(before.lines().count(), after.lines().count(), "{name}");
    }
}

#[test]
fn create_leaves_a_header_metadatos_wrote() {
    for (name, _) in OLDER {
        let mut text = Text::parse(&golden(name));
        assert!(!format_of(name).create(&mut text, &FIELDS), "{name}");
        assert_eq!(text.render(), golden(name), "{name}");
    }
}
