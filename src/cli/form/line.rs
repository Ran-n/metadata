// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 21:50:10.914017
//+ Revised: 	2026/11/28 21:50:10.914017
// -----------------------------------------------------------------------------

//! A one-line text input: the text, a cursor counted in characters, and what each key does to them.

use super::Key;

/// What a key did to the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edited {
    /// Still typing.
    Typing,
    /// Enter: keep the text.
    Done,
    /// Escape: drop it.
    Cancelled,
}

/// The text being typed and where the cursor is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    text: String,
    /// In characters, from 0 to the text's length.
    cursor: usize,
}

impl Line {
    /// `text` with the cursor at its end.
    pub fn new(text: &str) -> Self {
        Self { text: text.to_owned(), cursor: text.chars().count() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The cursor, in characters from the start.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Applies `key`: characters are inserted at the cursor, the arrows, Home and End move it, Backspace and Delete
    /// remove the character before or under it.
    pub fn apply(&mut self, key: Key) -> Edited {
        let length = self.text.chars().count();
        match key {
            Key::Char(typed) => {
                self.text.insert(self.byte(self.cursor), typed);
                self.cursor += 1;
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.byte(self.cursor));
            }
            Key::Delete if self.cursor < length => drop(self.text.remove(self.byte(self.cursor))),
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(length),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = length,
            Key::Enter | Key::Save => return Edited::Done,
            Key::Escape => return Edited::Cancelled,
            _ => {}
        }
        Edited::Typing
    }

    /// The byte index of character `index` (the text's length past its end).
    fn byte(&self, index: usize) -> usize {
        self.text.char_indices().nth(index).map_or(self.text.len(), |(byte, _)| byte)
    }
}
