/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:16.870058
+ Revised: 	2026/12/24 19:29:55.168310
*/

//! The composition root: reads the command line, runs the command on the file and reports the result.
//!
//! A file is written only when the command changed it. Every failure is reported on stderr with exit code 1; a
//! command line that can't be understood gets exit code 2 and the help.

use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use crate::cli::{self, Action, Command};
use crate::model::filetype;
use crate::model::header::{self, Fields, Format};
use crate::model::text::Text;
use crate::platform;

mod context;
mod failure;
mod settings;
mod update;

pub use context::{
    AutomaticCheck, Context, Download, Editor, Program, Prompt, Replaced, SystemEditor, Terminal, ThisProgram,
    administrator_run,
};
use failure::Failure;
pub use settings::AUTHOR_VARIABLE;

/// Exit code for a command line that can't be understood.
const USAGE_ERROR: u8 = 2;

/// Where the command writes its normal output and its errors.
pub struct Streams<O: Write, E: Write> {
    pub out: O,
    pub err: E,
}

/// What a command did when it didn't fail.
#[derive(Debug)]
enum Outcome {
    /// The header's lines, for `-v`.
    Shown(Vec<String>),
    /// The file was written.
    Written,
    /// There was nothing to do; the note says why.
    Unchanged(String),
    /// The file was written, with something the user should know.
    WrittenWithNote(String),
}

/// Runs the command given by `args` (without the program name) and returns the process exit code. When it is due,
/// the daily update check runs alongside the command (see `update::notice`).
pub fn run<O: Write, E: Write>(
    args: impl IntoIterator<Item = String>,
    streams: &mut Streams<O, E>,
    context: &mut Context<'_>,
) -> ExitCode {
    let command = cli::parse(args);
    let pending = match &command {
        Ok(Command::Help | Command::Version | Command::About | Command::Update(_)) | Err(_) => None,
        Ok(_) => update::start(context),
    };
    let code = dispatch(command, streams, context);
    update::finish(pending, Instant::now(), &mut streams.err);
    code
}

/// Runs the parsed command.
fn dispatch<O: Write, E: Write>(
    command: Result<Command, cli::ParseError>,
    streams: &mut Streams<O, E>,
    context: &mut Context<'_>,
) -> ExitCode {
    match command {
        Ok(Command::Help) => write_or_fail(&mut streams.out, &cli::help()),
        Ok(Command::Version) => write_or_fail(&mut streams.out, &cli::version()),
        Ok(Command::About) => {
            let lines = cli::about::lines(&update::build_line(&update::build(context.var)));
            write_or_fail(&mut streams.out, &lines.iter().map(|line| format!("{line}\n")).collect::<String>())
        }
        Ok(Command::Run(action, file)) => report(execute(action, &file, context), streams),
        Ok(Command::SetAuthor(author)) => report(settings::set_author(context, &author), streams),
        Ok(Command::ShowAuthor(file)) => report(settings::show_author(context, file.as_deref()), streams),
        Ok(Command::SetRepoGitIdentity(on)) => report(settings::set_repo_git_identity(context, on), streams),
        Ok(Command::ShowConfig) => report(settings::show_config(context), streams),
        Ok(Command::EditConfig(editor)) => report(settings::edit_config(context, editor), streams),
        Ok(Command::Update(action)) => {
            let result = update::update(context, action, &mut streams.err);
            report(result, streams)
        }
        Err(error) => {
            let message = format!("error: {error}\n\n{}", cli::help());
            write_or_fail(&mut streams.err, &message);
            ExitCode::from(USAGE_ERROR)
        }
    }
}

/// Reads `file`, applies `action` to its header and writes it back if that changed it.
fn execute(action: Action, file: &Path, context: &mut Context<'_>) -> Result<Outcome, Failure> {
    let mut text = load(file)?;
    let file_type = filetype::for_extension(file.extension().and_then(OsStr::to_str));
    let format = header::format_for(file_type).ok_or_else(|| Failure::NoComments(file.to_owned()))?;
    let name = file.display();
    match action {
        Action::View => Ok(Outcome::Shown(format.view(&text))),
        Action::Create if !format.view(&text).is_empty() => {
            Ok(Outcome::Unchanged(format!("{name} already has a header; it was left unchanged")))
        }
        Action::Create => create(format.as_ref(), &mut text, file, context),
        Action::Modify if format.touch(&mut text, &platform::local_timestamp()) => {
            modify_authors(format.as_ref(), &mut text, file, context)
        }
        Action::Modify => Err(Failure::NoRevised(file.to_owned())),
        Action::Delete if format.delete(&mut text) => save(&text, file),
        Action::Delete => Ok(Outcome::Unchanged(format!("{name} has no header; nothing was deleted"))),
    }
}

/// Adds a header naming the configured author; the author is looked up only when a header is really added.
fn create(format: &dyn Format, text: &mut Text, file: &Path, context: &mut Context<'_>) -> Result<Outcome, Failure> {
    let author = settings::find_author(context, file)?;
    format.create(text, &Fields { author: &author, stamp: &platform::local_timestamp() });
    save(text, file)
}

/// After `-m` set Revised: adds the current author to Authors when they aren't listed yet, then saves. With no
/// author set and nobody to ask, Revised is still saved and a note says Authors was left as it was.
fn modify_authors(
    format: &dyn Format,
    text: &mut Text,
    file: &Path,
    context: &mut Context<'_>,
) -> Result<Outcome, Failure> {
    let note = match settings::find_author(context, file) {
        Ok(author) => {
            format.add_author(text, &author);
            None
        }
        Err(Failure::NoAuthor) => {
            Some(format!("no author is set, so Authors in {} was left as it was", file.display()))
        }
        Err(failure) => return Err(failure),
    };
    save(text, file)?;
    Ok(note.map_or(Outcome::Written, Outcome::WrittenWithNote))
}

fn load(file: &Path) -> Result<Text, Failure> {
    let bytes = platform::read(file).map_err(|error| Failure::Read(file.to_owned(), error))?;
    let content = String::from_utf8(bytes).map_err(|_| Failure::NotText(file.to_owned()))?;
    Ok(Text::parse(&content))
}

fn save(text: &Text, file: &Path) -> Result<Outcome, Failure> {
    platform::replace(file, &text.render()).map_err(|error| Failure::Write(file.to_owned(), error))?;
    Ok(Outcome::Written)
}

/// Prints what the command did: the header on stdout, a note or an error on stderr.
fn report<O: Write, E: Write>(result: Result<Outcome, Failure>, streams: &mut Streams<O, E>) -> ExitCode {
    match result {
        Ok(Outcome::Shown(lines)) => {
            let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
            write_or_fail(&mut streams.out, &text)
        }
        Ok(Outcome::Written) => ExitCode::SUCCESS,
        Ok(Outcome::Unchanged(note) | Outcome::WrittenWithNote(note)) => {
            write_or_fail(&mut streams.err, &format!("note: {note}\n"))
        }
        Err(failure) => {
            write_or_fail(&mut streams.err, &format!("error: {failure}\n"));
            ExitCode::FAILURE
        }
    }
}

/// Writes `text`; a stream that can't be written to (a closed pipe) fails the command.
fn write_or_fail(stream: &mut impl Write, text: &str) -> ExitCode {
    match stream.write_all(text.as_bytes()).and_then(|()| stream.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
