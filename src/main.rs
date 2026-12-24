/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:16.735770
+ Revised: 	2026/12/24 19:29:57.764774
*/

//! The `metadata` command: hands its arguments, the real environment, the terminal, the editor, the settings screen
//! and the running program to the library and turns the outcome into an exit code.

use std::io;
use std::process::ExitCode;

use metadata::app::{self, AutomaticCheck, Context, Streams, SystemEditor, Terminal, ThisProgram};
use metadata::cli::tui::Tui;
use metadata::platform;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = app::administrator_run(&args, &platform::env_var) {
        return code;
    }
    let mut streams = Streams { out: io::stdout().lock(), err: io::stderr().lock() };
    let automatic_check = if platform::is_interactive() { AutomaticCheck::InTerminal } else { AutomaticCheck::Off };
    let mut context = Context {
        var: &platform::env_var,
        prompt: &mut Terminal,
        editor: &mut SystemEditor,
        screen: &mut Tui,
        program: &mut ThisProgram,
        automatic_check,
    };
    app::run(args, &mut streams, &mut context)
}
