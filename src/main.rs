// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 08:21:16.735770
//+ Revised: 	2026/11/28 21:50:11.324070
// -----------------------------------------------------------------------------

//! The `metadata` command: hands its arguments, the real environment, the terminal, the editor and the settings screen to the library and turns the
//! outcome into an exit code.

use std::io;
use std::process::ExitCode;

use metadata::app::{self, Context, Streams, SystemEditor, Terminal};
use metadata::cli::tui::Tui;
use metadata::platform;

fn main() -> ExitCode {
    let mut streams = Streams { out: io::stdout().lock(), err: io::stderr().lock() };
    let mut context =
        Context { var: &platform::env_var, prompt: &mut Terminal, editor: &mut SystemEditor, screen: &mut Tui };
    app::run(std::env::args().skip(1), &mut streams, &mut context)
}
