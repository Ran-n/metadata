/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.681199
+ Revised: 	2026/11/29 20:09:35.956760
*/

//! The `metadata-sign` command: hands its arguments, standard output and error, the key input and the environment to
//! the library and turns the outcome into an exit code.

use std::io;
use std::process::ExitCode;

use metadata::platform;
use metadata::tools::sign::{self, Stdin, Tool};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut tool = Tool { out: &mut io::stdout().lock(), input: &mut Stdin, var: &platform::env_var };
    sign::run(&args, &mut tool, &mut io::stderr().lock())
}
