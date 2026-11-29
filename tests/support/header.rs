// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 23:43:15.666901
//+ Revised: 	2026/11/29 02:51:35.106909
// -----------------------------------------------------------------------------

//! Helpers shared by the header tests: a fixed set of fields and one-call create and delete.

use metadata::model::filetype;
use metadata::model::header::{self, Fields, Format};
use metadata::model::text::Text;

pub const FIELDS: Fields<'static> = Fields { author: "A <a@example.com>", stamp: "2026/01/02 03:04:05.000006" };
pub const LATER: &str = "2026/02/03 04:05:06.000007";

pub fn format(extension: &str) -> Box<dyn Format> {
    header::format_for(filetype::for_extension(Some(extension))).expect("a format with comments")
}

/// `content` after `-c`; fails the test when create changed nothing.
pub fn create(extension: &str, content: &str) -> String {
    let mut text = Text::parse(content);
    assert!(format(extension).create(&mut text, &FIELDS), "create changed nothing on {content:?}");
    text.render()
}

/// `content` after `-d`; fails the test when delete changed nothing.
pub fn delete(extension: &str, content: &str) -> String {
    let mut text = Text::parse(content);
    assert!(format(extension).delete(&mut text), "delete changed nothing on {content:?}");
    text.render()
}
