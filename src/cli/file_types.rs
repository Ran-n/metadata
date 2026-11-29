/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 02:51:34.502511
+ Revised: 	2026/11/29 20:09:36.852698
*/

//! The help's list of file types: one line per way of writing a header, with the extensions that use it, wrapped to
//! fit the terminal.

use crate::model::filetype::{self, Lines, Style};

const NO_COMMENTS: &str = "no comments";

/// How wide the help's lines may get.
const WIDTH: usize = 118;
/// Where the extensions start on each line.
const COLUMN: usize = 16;

/// Every known extension grouped by how its header is written; the `#` group ends with "and any other file", and
/// the formats without comments are marked as refused.
pub(super) fn listing() -> String {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for known in &filetype::KNOWN {
        let marker = marker(known.style);
        let extensions = known.extensions.iter().map(|extension| format!(".{extension}"));
        match groups.iter_mut().find(|(seen, _)| *seen == marker) {
            Some((_, words)) => words.extend(extensions),
            None => groups.push((marker, extensions.collect())),
        }
    }
    for (marker, words) in &mut groups {
        match marker.as_str() {
            "#" => words.push("and any other file".to_owned()),
            NO_COMMENTS => words.push("(refused)".to_owned()),
            _ => {}
        }
    }
    groups.iter().map(|(marker, words)| wrapped(marker, words)).collect()
}

/// How a style reads in the list: the comment's opener and closer, or what happens instead.
fn marker(style: Style) -> String {
    match style {
        Style::Docstring => "\"\"\"docstring".to_owned(),
        Style::Lines(Lines { open, close: "" }) => open.to_owned(),
        Style::Lines(Lines { open, close }) => format!("{open} {}", close.trim()),
        Style::Block { open, close, .. } => format!("{open} {}", close.trim()),
        Style::Uncommented => NO_COMMENTS.to_owned(),
    }
}

/// `marker` and the words after it, the words wrapped onto lines that start at [`COLUMN`].
fn wrapped(marker: &str, words: &[String]) -> String {
    let mut out = format!("  {marker:<width$}", width = COLUMN - 2);
    let mut length = out.chars().count();
    for word in words {
        if length > COLUMN && length + 1 + word.chars().count() > WIDTH {
            out.push('\n');
            out.push_str(&" ".repeat(COLUMN));
            length = COLUMN;
        } else if length > COLUMN {
            out.push(' ');
            length += 1;
        }
        out.push_str(word);
        length += word.chars().count();
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_comment_with_a_closer_shows_both() {
        assert_eq!(marker(Style::Lines(Lines { open: "/*", close: " */" })), "/* */");
        assert_eq!(marker(Style::Lines(Lines { open: "#", close: "" })), "#");
    }
}
