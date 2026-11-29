// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:50:11.051864
//+ Revised: 	2026/11/28 21:50:11.051864
// -----------------------------------------------------------------------------

//! Lines of the settings file that set nothing, so the person editing it can tell a typo from a setting.

use std::fmt;

use super::KEYS;

/// A line the settings don't use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ignored {
    /// Neither blank, a `#` comment, nor `key = value`.
    NotASetting { line: usize },
    /// `key = value` with a key the settings don't have.
    Unknown { line: usize, key: String },
    /// A key set again; only its first line counts.
    Repeated { line: usize, key: &'static str, first: usize },
}

impl fmt::Display for Ignored {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASetting { line } => write!(f, "line {line} is ignored: it isn't a setting (key = value)"),
            Self::Unknown { line, key } => write!(f, "line {line} is ignored: there is no setting '{key}'"),
            Self::Repeated { line, key, first } => write!(f, "line {line} is ignored: line {first} already sets {key}"),
        }
    }
}

/// The lines of `text` that set nothing, in order.
pub fn ignored(text: &str) -> Vec<Ignored> {
    let mut first_lines: Vec<(&'static str, usize)> = Vec::new();
    let mut found = Vec::new();
    for (index, text_line) in text.lines().enumerate() {
        let line = index + 1;
        let Some(key) = setting_key(text_line) else { continue };
        match (KEYS.iter().find(|known| **known == key), key) {
            (None, "") => found.push(Ignored::NotASetting { line }),
            (None, key) => found.push(Ignored::Unknown { line, key: key.to_owned() }),
            (Some(known), _) => match first_lines.iter().find(|(seen, _)| seen == known) {
                Some(&(key, first)) => found.push(Ignored::Repeated { line, key, first }),
                None => first_lines.push((known, line)),
            },
        }
    }
    found
}

/// The key of a `key = value` line, `""` for a line that isn't one, `None` for a blank or comment line.
fn setting_key(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    Some(line.split_once('=').map_or("", |(key, _)| key.trim()))
}
