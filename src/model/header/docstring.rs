/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.511156
+ Revised: 	2026/11/29 14:30:02.203691
*/

//! The header as fields at the top of Python's module docstring: one `Label: value` line per field, then a blank
//! line before the docstring's own text. A file without a module docstring gets one that holds only the fields.

use super::{AUTHORS, CREATED, Fields, Format, REVISED, add_to_list, default_shebang, has_label, lead_lines};
use crate::model::text::Text;

const QUOTES: &str = "\"\"\"";
const LABELS: [&str; 3] = [AUTHORS, CREATED, REVISED];

pub(super) struct Docstring {
    pub(super) shebang: Option<&'static str>,
}

/// Where the module docstring is: the lines that open and close it (the same line for a one-line docstring).
struct Span {
    open: usize,
    close: usize,
}

fn is_field(line: &str) -> bool {
    LABELS.iter().any(|label| has_label(line, label))
}

fn field_lines(fields: &Fields<'_>) -> [String; 3] {
    [
        format!("{AUTHORS}: {}", fields.author),
        format!("{CREATED}: {}", fields.stamp),
        format!("{REVISED}: {}", fields.stamp),
    ]
}

/// The module docstring: the first line that is neither blank nor a comment, when it opens with `"""`.
fn find(text: &Text) -> Option<Span> {
    let open = text.lines().enumerate().skip(lead_lines(text, None)).find_map(|(index, line)| {
        let line = line.trim();
        (!line.is_empty() && !line.starts_with('#')).then_some(index)
    })?;
    let after = text.line(open)?.trim_start().strip_prefix(QUOTES)?;
    if after.contains(QUOTES) {
        return Some(Span { open, close: open });
    }
    let close =
        text.lines().enumerate().skip(open + 1).find_map(|(index, line)| line.contains(QUOTES).then_some(index))?;
    Some(Span { open, close })
}

/// The index of the header's field labelled `label`.
fn field_named(text: &Text, label: &str) -> Option<usize> {
    let span = find(text)?;
    field_indices(text, &span).into_iter().find(|&index| text.line(index).is_some_and(|line| has_label(line, label)))
}

/// The header's field lines inside the docstring.
fn field_indices(text: &Text, span: &Span) -> Vec<usize> {
    (span.open + 1..span.close).filter(|&index| text.line(index).is_some_and(is_field)).collect()
}

/// Puts the fields at the top of an existing docstring, with a blank line before its own text. A one-line
/// docstring (`"""Summary."""`) becomes a multi-line one.
fn merge(text: &mut Text, span: &Span, fields: &Fields<'_>) {
    let opener = text.line(span.open).unwrap_or_default().trim();
    let own = opener.strip_prefix(QUOTES).unwrap_or(opener).to_owned();
    let mut lines = vec![QUOTES.to_owned()];
    lines.extend(field_lines(fields));
    if span.open == span.close {
        let (summary, tail) = own.split_once(QUOTES).unwrap_or((&own, ""));
        lines.extend([String::new(), summary.to_owned(), format!("{QUOTES}{tail}")]);
    } else if !own.trim().is_empty() {
        lines.extend([String::new(), own]);
    } else if span.close > span.open + 1 {
        lines.push(String::new());
    }
    text.replace(span.open, lines);
}

/// After the fields are gone: drops a docstring left empty (and the blank line after it), or else the blank line
/// that separated the fields from the docstring's own text.
fn remove_leftovers(text: &mut Text, span: &Span) {
    let is_quotes = |index: usize| text.line(index).is_some_and(|line| line.trim() == QUOTES);
    let is_blank = |index: usize| text.line(index).is_some_and(|line| line.trim().is_empty());
    let first = span.open + 1;
    if span.close == first && is_quotes(span.open) && is_quotes(span.close) {
        let end = span.close + 1 + usize::from(is_blank(span.close + 1));
        text.remove(span.open..end);
    } else if first < span.close && is_blank(first) {
        text.remove(first..first + 1);
    }
}

/// Adds a module docstring that holds only the fields, below the file's own shebang.
fn add_docstring(text: &mut Text, fields: &Fields<'_>) {
    let mut lines = vec![QUOTES.to_owned()];
    lines.extend(field_lines(fields));
    lines.extend([QUOTES.to_owned(), String::new()]);
    text.insert(lead_lines(text, None), lines);
}

impl Format for Docstring {
    fn view(&self, text: &Text) -> Vec<String> {
        let Some(span) = find(text) else { return Vec::new() };
        let indices = field_indices(text, &span);
        indices.into_iter().filter_map(|index| text.line(index)).map(|line| line.trim_end().to_owned()).collect()
    }

    fn value(&self, text: &Text, label: &str) -> Option<String> {
        let line = text.line(field_named(text, label)?)?;
        line.get(label.len() + 1..).map(|value| value.trim().to_owned())
    }

    fn create(&self, text: &mut Text, fields: &Fields<'_>) -> bool {
        match find(text) {
            Some(span) if !field_indices(text, &span).is_empty() => return false,
            Some(span) => merge(text, &span, fields),
            None => add_docstring(text, fields),
        }
        let shebang = default_shebang(text, self.shebang);
        text.insert(0, shebang);
        true
    }

    fn touch(&self, text: &mut Text, stamp: &str) -> bool {
        let Some(index) = field_named(text, REVISED) else { return false };
        text.set(index, format!("{REVISED}: {stamp}"));
        true
    }

    fn add_author(&self, text: &mut Text, author: &str) -> bool {
        let Some(index) = field_named(text, AUTHORS) else { return false };
        let current = text.line(index).and_then(|line| line.get(AUTHORS.len() + 1..)).unwrap_or_default();
        let Some(list) = add_to_list(current, author) else { return false };
        text.set(index, format!("{AUTHORS}: {list}"));
        true
    }

    fn delete(&self, text: &mut Text) -> bool {
        let Some(span) = find(text) else { return false };
        let fields = field_indices(text, &span);
        if fields.is_empty() {
            return false;
        }
        for &index in fields.iter().rev() {
            text.remove(index..index + 1);
        }
        remove_leftovers(text, &Span { open: span.open, close: span.close - fields.len() });
        true
    }
}
