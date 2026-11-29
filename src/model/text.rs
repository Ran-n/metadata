// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 23:43:15.415703
//+ Revised: 	2026/11/26 23:43:15.415703
// -----------------------------------------------------------------------------

//! A file's text as lines that keep their own line endings, so writing it back changes only the lines that were
//! edited: LF stays LF, CRLF stays CRLF, a BOM and a missing final newline are kept.

use std::ops::Range;

const BOM: char = '\u{feff}';
const LF: &str = "\n";
const CRLF: &str = "\r\n";

/// One line: its text and the line break that ended it (empty for a last line without one).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    body: String,
    end: &'static str,
}

/// The whole file. New lines get the file's own line break: the first one it uses, else LF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    bom: bool,
    newline: &'static str,
    lines: Vec<Line>,
}

impl Text {
    /// Splits `content` into lines, remembering each line's break.
    pub fn parse(content: &str) -> Self {
        let (bom, rest) = content.strip_prefix(BOM).map_or((false, content), |rest| (true, rest));
        let lines: Vec<Line> = rest.split_inclusive('\n').map(split_line).collect();
        let newline = lines.iter().map(|line| line.end).find(|end| !end.is_empty()).unwrap_or(LF);
        Self { bom, newline, lines }
    }

    /// The file's content, byte for byte as parsed apart from the edited lines.
    pub fn render(&self) -> String {
        let mut out = String::new();
        if self.bom {
            out.push(BOM);
        }
        for line in &self.lines {
            out.push_str(&line.body);
            out.push_str(line.end);
        }
        out
    }

    /// The number of lines.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether the file has no lines at all.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Line `index` without its line break.
    pub fn line(&self, index: usize) -> Option<&str> {
        self.lines.get(index).map(|line| line.body.as_str())
    }

    /// Every line without its line break.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|line| line.body.as_str())
    }

    /// Changes the text of line `index`, keeping its line break.
    ///
    /// # Panics
    /// When there is no line `index`.
    pub fn set(&mut self, index: usize, body: String) {
        self.lines[index].body = body;
    }

    /// Inserts `bodies` before line `at`. Inserting after a last line that has no line break gives that line one and
    /// leaves the new last line without one, so the file still doesn't end in a newline.
    ///
    /// # Panics
    /// When `at` is past the end.
    pub fn insert(&mut self, at: usize, bodies: Vec<String>) {
        let mut new = self.new_lines(bodies);
        if at == self.lines.len()
            && let Some(last) = self.lines.last_mut()
            && last.end.is_empty()
        {
            last.end = self.newline;
            if let Some(new_last) = new.last_mut() {
                new_last.end = "";
            }
        }
        self.lines.splice(at..at, new);
    }

    /// Replaces line `index` with `bodies`; the last of them keeps the replaced line's break.
    ///
    /// # Panics
    /// When there is no line `index`.
    pub fn replace(&mut self, index: usize, bodies: Vec<String>) {
        let end = self.lines[index].end;
        let mut new = self.new_lines(bodies);
        if let Some(last) = new.last_mut() {
            last.end = end;
        }
        self.lines.splice(index..=index, new);
    }

    /// Removes the lines in `range`. Removing the last lines of a file without a final newline leaves the new last
    /// line without one: the inverse of [`Text::insert`].
    ///
    /// # Panics
    /// When `range` reaches past the end.
    pub fn remove(&mut self, range: Range<usize>) {
        let ends_file = range.end == self.lines.len() && !range.is_empty();
        let unterminated = self.lines.last().is_some_and(|line| line.end.is_empty());
        self.lines.drain(range);
        if ends_file
            && unterminated
            && let Some(last) = self.lines.last_mut()
        {
            last.end = "";
        }
    }

    fn new_lines(&self, bodies: Vec<String>) -> Vec<Line> {
        bodies.into_iter().map(|body| Line { body, end: self.newline }).collect()
    }
}

/// One piece from `split_inclusive('\n')`: its text and its break. A lone `\r` stays part of the text.
fn split_line(piece: &str) -> Line {
    if let Some(body) = piece.strip_suffix(CRLF) {
        Line { body: body.to_owned(), end: CRLF }
    } else if let Some(body) = piece.strip_suffix(LF) {
        Line { body: body.to_owned(), end: LF }
    } else {
        Line { body: piece.to_owned(), end: "" }
    }
}
