/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.487659
+ Revised: 	2026/11/29 14:30:02.176219
*/

//! The header as a block of line comments: a dashed separator, one `<open>+ Label: \tvalue<close>` line per field,
//! another separator and a blank line. For the types without block comments, and for headers metadatos wrote.

use std::ops::Range;

use super::{AUTHORS, CREATED, Fields, Format, REVISED, add_to_list, default_shebang, lead_lines};
use crate::model::text::Text;

/// Marks a field line, right after the comment opener.
const INDICATOR: &str = "+";
/// Width of a separator line without its closer, as metadatos wrote it.
const SEPARATOR_WIDTH: usize = 80;

pub(super) struct Comment {
    pub(super) open: &'static str,
    pub(super) close: &'static str,
    pub(super) shebang: Option<&'static str>,
    /// The start of a first line that stays above the header.
    pub(super) lead: Option<&'static str>,
}

impl Comment {
    fn is_field(&self, line: &str) -> bool {
        line.strip_prefix(self.open).is_some_and(|rest| rest.starts_with(INDICATOR))
    }

    /// The value of the field line `line` when its label is `label`: the text after the colon, without the closer.
    fn value_of<'a>(&self, line: &'a str, label: &str) -> Option<&'a str> {
        let rest = line.strip_prefix(self.open)?.strip_prefix(INDICATOR)?.trim_start();
        let value = rest.strip_prefix(label)?.strip_prefix(':')?.trim();
        Some(value.strip_suffix(self.close.trim()).unwrap_or(value).trim())
    }

    /// The index of the field line labelled `label`.
    fn field_named(&self, text: &Text, label: &str) -> Option<usize> {
        self.fields(text)?.find(|&index| text.line(index).is_some_and(|line| self.value_of(line, label).is_some()))
    }

    /// A comment holding only dashes (at least three), whatever its width.
    fn is_separator(&self, line: &str) -> bool {
        let Some(rest) = line.strip_prefix(self.open).map(str::trim) else { return false };
        let dashes = rest.strip_suffix(self.close.trim()).unwrap_or(rest).trim();
        dashes.len() >= 3 && dashes.bytes().all(|byte| byte == b'-')
    }

    /// The first run of field lines.
    fn fields(&self, text: &Text) -> Option<Range<usize>> {
        let start = text.lines().position(|line| self.is_field(line))?;
        let count = text.lines().skip(start).take_while(|line| self.is_field(line)).count();
        Some(start..start + count)
    }

    /// The field lines with the separators around them and the blank line after.
    fn block(&self, text: &Text) -> Option<Range<usize>> {
        let fields = self.fields(text)?;
        let is_separator = |index: usize| text.line(index).is_some_and(|line| self.is_separator(line));
        let start = fields.start - usize::from(fields.start > 0 && is_separator(fields.start - 1));
        let mut end = fields.end + usize::from(is_separator(fields.end));
        end += usize::from(text.line(end).is_some_and(|line| line.trim().is_empty()));
        Some(start..end)
    }

    fn field_line(&self, label: &str, value: &str) -> String {
        format!("{}{INDICATOR} {label}: \t{value}{}", self.open, self.close)
    }

    fn separator(&self) -> String {
        let dashes = "-".repeat(SEPARATOR_WIDTH.saturating_sub(self.open.len() + 1));
        format!("{} {dashes}{}", self.open, self.close)
    }
}

impl Format for Comment {
    fn view(&self, text: &Text) -> Vec<String> {
        let Some(fields) = self.fields(text) else { return Vec::new() };
        fields.filter_map(|index| text.line(index)).map(|line| line.trim_end().to_owned()).collect()
    }

    fn value(&self, text: &Text, label: &str) -> Option<String> {
        text.line(self.field_named(text, label)?).and_then(|line| self.value_of(line, label)).map(str::to_owned)
    }

    fn create(&self, text: &mut Text, fields: &Fields<'_>) -> bool {
        if self.fields(text).is_some() {
            return false;
        }
        let mut lines = default_shebang(text, self.shebang);
        lines.extend([
            self.separator(),
            self.field_line(AUTHORS, fields.author),
            self.field_line(CREATED, fields.stamp),
            self.field_line(REVISED, fields.stamp),
            self.separator(),
            String::new(),
        ]);
        text.insert(lead_lines(text, self.lead), lines);
        true
    }

    fn touch(&self, text: &mut Text, stamp: &str) -> bool {
        let Some(index) = self.field_named(text, REVISED) else { return false };
        text.set(index, self.field_line(REVISED, stamp));
        true
    }

    fn add_author(&self, text: &mut Text, author: &str) -> bool {
        let Some(index) = self.field_named(text, AUTHORS) else { return false };
        let current = text.line(index).and_then(|line| self.value_of(line, AUTHORS)).unwrap_or_default();
        let Some(list) = add_to_list(current, author) else { return false };
        text.set(index, self.field_line(AUTHORS, &list));
        true
    }

    fn delete(&self, text: &mut Text) -> bool {
        let Some(block) = self.block(text) else { return false };
        text.remove(block);
        true
    }
}
