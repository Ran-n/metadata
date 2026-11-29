/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 14:05:29.054647
+ Revised: 	2026/11/29 14:30:02.148504
*/

//! The header as one block comment: the opener on its own line, one `+ Label: \tvalue` line per field, the closer
//! on its own line, and a blank line. Nothing is indented, which is how rustfmt leaves a block comment that
//! starts in the first column.

use std::ops::Range;

use super::{AUTHORS, CREATED, Fields, Format, REVISED, add_to_list, default_shebang, has_label, lead_lines};
use crate::model::text::Text;

const LABELS: [&str; 3] = [AUTHORS, CREATED, REVISED];

pub(super) struct Block {
    pub(super) open: &'static str,
    pub(super) close: &'static str,
    pub(super) shebang: Option<&'static str>,
    /// The start of a first line that stays above the header.
    pub(super) lead: Option<&'static str>,
}

/// The text after a field line's `+`, when the line is one.
fn field_text(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix('+')?.trim_start();
    LABELS.iter().any(|label| has_label(rest, label)).then_some(rest)
}

/// The value of the field line `line` when its label is `label`.
fn value_of<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    field_text(line)?.strip_prefix(label)?.strip_prefix(':').map(str::trim)
}

fn field_line(label: &str, value: &str) -> String {
    format!("+ {label}: \t{value}")
}

impl Block {
    /// The field lines of the first block that holds only fields between its opener and its closer.
    fn fields(&self, text: &Text) -> Option<Range<usize>> {
        let lines: Vec<&str> = text.lines().collect();
        lines.iter().enumerate().find_map(|(open, line)| {
            let start = open + 1;
            let count = lines.get(start..)?.iter().take_while(|line| field_text(line).is_some()).count();
            let closed = lines.get(start + count).is_some_and(|line| line.trim() == self.close.trim());
            (line.trim() == self.open && count > 0 && closed).then_some(start..start + count)
        })
    }

    /// The index of the field line labelled `label`.
    fn field_named(&self, text: &Text, label: &str) -> Option<usize> {
        self.fields(text)?.find(|&index| text.line(index).is_some_and(|line| value_of(line, label).is_some()))
    }
}

impl Format for Block {
    fn view(&self, text: &Text) -> Vec<String> {
        let Some(fields) = self.fields(text) else { return Vec::new() };
        fields.filter_map(|index| text.line(index)).map(|line| line.trim_end().to_owned()).collect()
    }

    fn value(&self, text: &Text, label: &str) -> Option<String> {
        text.line(self.field_named(text, label)?).and_then(|line| value_of(line, label)).map(str::to_owned)
    }

    fn create(&self, text: &mut Text, fields: &Fields<'_>) -> bool {
        if self.fields(text).is_some() {
            return false;
        }
        let mut lines = default_shebang(text, self.shebang);
        lines.extend([
            self.open.to_owned(),
            field_line(AUTHORS, fields.author),
            field_line(CREATED, fields.stamp),
            field_line(REVISED, fields.stamp),
            self.close.to_owned(),
            String::new(),
        ]);
        text.insert(lead_lines(text, self.lead), lines);
        true
    }

    fn touch(&self, text: &mut Text, stamp: &str) -> bool {
        let Some(index) = self.field_named(text, REVISED) else { return false };
        text.set(index, field_line(REVISED, stamp));
        true
    }

    fn add_author(&self, text: &mut Text, author: &str) -> bool {
        let Some(index) = self.field_named(text, AUTHORS) else { return false };
        let current = text.line(index).and_then(|line| value_of(line, AUTHORS)).unwrap_or_default();
        let Some(list) = add_to_list(current, author) else { return false };
        text.set(index, field_line(AUTHORS, &list));
        true
    }

    fn delete(&self, text: &mut Text) -> bool {
        let Some(fields) = self.fields(text) else { return false };
        let end = fields.end + 1;
        let end = end + usize::from(text.line(end).is_some_and(|line| line.trim().is_empty()));
        text.remove(fields.start - 1..end);
        true
    }
}
