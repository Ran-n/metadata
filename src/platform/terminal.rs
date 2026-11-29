// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 18:55:29.514459
//+ Revised: 	2026/11/28 18:57:35.572996
// -----------------------------------------------------------------------------

//! Asking the user a question in the terminal.

use std::io::{self, BufRead, IsTerminal, Write};

/// Whether someone is there to answer: stdin and stderr are both a terminal (not a pipe, a file or a hook).
pub fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

/// Prints `question` on stderr and reads one line from stdin; `None` at the end of input.
pub fn ask(question: &str) -> io::Result<Option<String>> {
    ask_with(question, &mut io::stderr().lock(), &mut io::stdin().lock())
}

/// [`ask`] on any output and input.
pub fn ask_with(question: &str, output: &mut impl Write, input: &mut impl BufRead) -> io::Result<Option<String>> {
    output.write_all(question.as_bytes())?;
    output.flush()?;
    let mut line = String::new();
    let read = input.read_line(&mut line)?;
    Ok((read > 0).then(|| line.trim_end_matches(['\r', '\n']).to_owned()))
}
