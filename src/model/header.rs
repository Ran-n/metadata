/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.464292
+ Revised: 	2026/11/29 14:30:02.122117
*/

//! The header's fields and the choice of how a file type writes them.
//!
//! The two formats are `comment` (a block of comment lines) and `docstring` (fields at the top of Python's module
//! docstring); [`format_for`] picks one for a [`FileType`]. Both keep a file's own shebang (or the line its type needs
//! first, such as `<?xml`) on line 1 and add the type's default shebang only to a file that has none.

mod block;
mod comment;
mod docstring;
mod legacy;

use super::filetype::{FileType, Lines, Style};
use super::text::Text;

pub const AUTHORS: &str = "Authors";
pub const CREATED: &str = "Created";
pub const REVISED: &str = "Revised";

/// The values a new header gets.
#[derive(Debug, Clone, Copy)]
pub struct Fields<'a> {
    pub author: &'a str,
    /// The date and time written as Created and Revised.
    pub stamp: &'a str,
}

/// What a header format does to a file's text. Each method that edits returns whether it changed anything.
pub trait Format {
    /// The header's field lines as written in the file; empty when there is no header.
    fn view(&self, text: &Text) -> Vec<String>;
    /// The value of the header's field labelled `label`, when the header has one.
    fn value(&self, text: &Text, label: &str) -> Option<String>;
    /// Adds a header, unless the file already has one.
    fn create(&self, text: &mut Text, fields: &Fields<'_>) -> bool;
    /// Sets the Revised field to `stamp`; false when there is none.
    fn touch(&self, text: &mut Text, stamp: &str) -> bool;
    /// Removes the header and the lines that only existed to hold it.
    fn delete(&self, text: &mut Text) -> bool;
    /// Adds `author` to the Authors field unless they are already listed; false when nothing changed.
    fn add_author(&self, text: &mut Text, author: &str) -> bool;
}

/// The Authors list (`A <a@x>, B <b@x>`) with `author` added at the end, or `None` when they are already in it.
/// Two entries are the same person when their e-mails match (ignoring case), or, without e-mails, their whole text.
pub fn add_to_list(list: &str, author: &str) -> Option<String> {
    let list = list.trim();
    let author = author.trim();
    let mut entries = list.split(',').map(str::trim).filter(|entry| !entry.is_empty());
    if entries.any(|entry| same_person(entry, author)) {
        return None;
    }
    Some(if list.is_empty() { author.to_owned() } else { format!("{list}, {author}") })
}

fn same_person(one: &str, other: &str) -> bool {
    match (email(one), email(other)) {
        (Some(one), Some(other)) => one.eq_ignore_ascii_case(other),
        _ => one.eq_ignore_ascii_case(other),
    }
}

/// The address inside the last `<…>` of an entry.
fn email(entry: &str) -> Option<&str> {
    let (_, rest) = entry.rsplit_once('<')?;
    rest.split_once('>').map(|(address, _)| address.trim())
}

/// The header format of `file_type`, or `None` when the format has no comments to hold one.
pub fn format_for(file_type: &FileType) -> Option<Box<dyn Format>> {
    let FileType { shebang, lead, .. } = *file_type;
    let current: Box<dyn Format> = match file_type.style {
        Style::Docstring => Box::new(docstring::Docstring { shebang }),
        Style::Lines(lines) => line_comments(lines, file_type),
        Style::Block { open, close } => Box::new(block::Block { open, close, shebang, lead }),
        Style::Uncommented => return None,
    };
    Some(match file_type.legacy {
        Some(lines) => Box::new(legacy::Legacy { current, older: line_comments(lines, file_type) }),
        None => current,
    })
}

fn line_comments(lines: Lines, file_type: &FileType) -> Box<dyn Format> {
    let Lines { open, close } = lines;
    Box::new(comment::Comment { open, close, shebang: file_type.shebang, lead: file_type.lead })
}

/// How many lines at the top must stay there: 1 for a shebang or a line starting with `lead` (in any case), else 0.
/// `#![` opens a Rust inner attribute, not a shebang.
fn lead_lines(text: &Text, lead: Option<&str>) -> usize {
    let is_lead = |line: &str| {
        lead.is_some_and(|lead| line.get(..lead.len()).is_some_and(|start| start.eq_ignore_ascii_case(lead)))
    };
    usize::from(text.line(0).is_some_and(|line| (line.starts_with("#!") && !line.starts_with("#![")) || is_lead(line)))
}

/// Whether `text` starts with `label` and a colon (`Revised:`).
fn has_label(text: &str, label: &str) -> bool {
    text.strip_prefix(label).is_some_and(|rest| rest.starts_with(':'))
}

/// The lines a header goes after: the type's default shebang when the file has none of its own.
fn default_shebang(text: &Text, shebang: Option<&str>) -> Vec<String> {
    if lead_lines(text, None) == 0 { shebang.map(str::to_owned).into_iter().collect() } else { Vec::new() }
}
