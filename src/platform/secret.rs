/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.473617
+ Revised: 	2026/11/29 20:09:46.777941
*/

//! Secret material: random keys, and reading a key that must not be shown on the screen.

use std::io::{self, IsTerminal, Read, Write};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::terminal;

/// 32 bytes from the operating system's secure random source.
pub fn random_key() -> io::Result<[u8; 32]> {
    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(key)
}

/// A secret typed at `prompt` (on stderr) without being shown, when stdin is a terminal; otherwise all of stdin, so a
/// decrypted key can be piped in.
pub fn read_secret(prompt: &str) -> io::Result<String> {
    if !io::stdin().is_terminal() {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    let mut stderr = io::stderr();
    stderr.write_all(prompt.as_bytes())?;
    stderr.flush()?;
    terminal::enable_raw_mode()?;
    let typed = read_hidden();
    let restored = terminal::disable_raw_mode();
    stderr.write_all(b"\n")?;
    let typed = typed?;
    restored?;
    Ok(typed)
}

/// Keys pressed until Enter, in raw mode so nothing is echoed; Ctrl+C or Escape gives up.
fn read_hidden() -> io::Result<String> {
    let mut typed = String::new();
    loop {
        let Event::Key(KeyEvent { code, modifiers, kind: KeyEventKind::Press, .. }) = event::read()? else { continue };
        match code {
            KeyCode::Enter => return Ok(typed),
            KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Esc => break,
            KeyCode::Backspace => drop(typed.pop()),
            KeyCode::Char(character) => typed.push(character),
            _ => {}
        }
    }
    Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"))
}
