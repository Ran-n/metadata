/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.691111
+ Revised: 	2026/12/24 19:29:59.091693
*/

//! `app::run` in-process, with a scripted prompt and environment: the first-run question for the author, and
//! streams that refuse to be written to.

use std::cell::Cell;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use metadata::app::{AutomaticCheck, Context, Download, Editor, Program, Prompt, Replaced, Streams, run};
use metadata::cli::form::Form;
use metadata::cli::tui::{Save, SettingsScreen};
use tempfile::TempDir;

/// A stream whose every write fails, as when the output is piped into a closed program.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Answers every question with `answer` and counts the questions.
struct Scripted {
    answer: io::Result<Option<String>>,
    asked: Cell<usize>,
    last_question: String,
}

impl Scripted {
    fn new(answer: io::Result<Option<String>>) -> Self {
        Self { answer, asked: Cell::new(0), last_question: String::new() }
    }
}

impl Prompt for Scripted {
    fn ask(&mut self, question: &str) -> io::Result<Option<String>> {
        self.asked.set(self.asked.get() + 1);
        self.last_question = question.to_owned();
        match &self.answer {
            Ok(answer) => Ok(answer.clone()),
            Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
        }
    }
}

/// An editor these tests never open.
struct NoEditor;

impl Editor for NoEditor {
    fn edit(&mut self, _: &str, _: &Path) -> io::Result<()> {
        unreachable!("no test here opens the editor")
    }
}

/// A settings screen these tests never open.
struct NoScreen;

/// A program no test here replaces.
struct NoProgram;

impl Program for NoProgram {
    fn replace_with(&mut self, _: &Download) -> Result<Replaced, (PathBuf, io::Error)> {
        Err((PathBuf::from("none"), io::Error::other("no program is replaced in these tests")))
    }
}

impl SettingsScreen for NoScreen {
    fn edit(&mut self, _: Form, _: Save<'_>) -> io::Result<()> {
        unreachable!("no test here opens the settings screen")
    }
}

/// A temporary folder with a file to stamp and a settings path (not created yet).
struct Place {
    dir: TempDir,
}

impl Place {
    fn new() -> Self {
        let place = Self { dir: tempfile::tempdir().expect("a temporary folder") };
        fs::write(place.file(), "echo hi\n").expect("the test file is written");
        place
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("a.sh")
    }

    fn settings(&self) -> PathBuf {
        self.dir.path().join("settings").join("config.toml")
    }

    /// Runs `metadata <args>` with only `METADATA_CONFIG` set, and returns the exit code and stderr.
    fn run(&self, args: &[&str], prompt: &mut Scripted) -> (ExitCode, String) {
        let settings = self.settings();
        let var = move |key: &str| (key == "METADATA_CONFIG").then(|| settings.display().to_string());
        let mut context = Context {
            var: &var,
            prompt,
            editor: &mut NoEditor,
            screen: &mut NoScreen,
            program: &mut NoProgram,
            automatic_check: AutomaticCheck::Off,
        };
        let mut streams = Streams { out: Vec::new(), err: Vec::new() };
        let code = run(args.iter().map(|arg| (*arg).to_owned()), &mut streams, &mut context);
        (code, String::from_utf8(streams.err).expect("utf-8"))
    }

    fn create(&self, prompt: &mut Scripted) -> (ExitCode, String) {
        let file = self.file().display().to_string();
        self.run(&["-c", &file], prompt)
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

// ---- the first run ----

#[test]
fn the_first_create_asks_for_the_author_saves_it_and_uses_it() {
    let place = Place::new();
    let mut prompt = Scripted::new(Ok(Some("  Alba <alba@example.com> ".into())));
    assert_eq!(place.create(&mut prompt).0, ExitCode::SUCCESS);
    assert_eq!(prompt.asked.get(), 1);
    assert!(prompt.last_question.contains("No author is set") && prompt.last_question.contains("config.toml"));
    assert!(read(&place.settings()).contains("author = \"Alba <alba@example.com>\"\n"));
    assert!(read(&place.file()).contains("#+ Authors: \tAlba <alba@example.com>\n"));
}

#[test]
fn once_saved_the_author_is_not_asked_again() {
    let place = Place::new();
    place.create(&mut Scripted::new(Ok(Some("Alba".into()))));
    fs::write(place.file(), "echo again\n").expect("written");
    let mut prompt = Scripted::new(Ok(Some("Someone else".into())));
    assert_eq!(place.create(&mut prompt).0, ExitCode::SUCCESS);
    assert_eq!(prompt.asked.get(), 0);
    assert!(read(&place.file()).contains("Authors: \tAlba\n"));
}

#[test]
fn a_blank_answer_or_no_answer_saves_nothing_and_fails() {
    for answer in [Some("   ".to_owned()), None] {
        let place = Place::new();
        let (code, err) = place.create(&mut Scripted::new(Ok(answer)));
        assert_eq!(code, ExitCode::FAILURE);
        assert!(err.contains("no author for new headers"), "{err}");
        assert!(!place.settings().exists());
        assert_eq!(read(&place.file()), "echo hi\n");
    }
}

#[test]
fn a_prompt_that_fails_is_reported() {
    let place = Place::new();
    let (code, err) = place.create(&mut Scripted::new(Err(io::Error::other("no console"))));
    assert_eq!(code, ExitCode::FAILURE);
    assert!(err.contains("cannot ask: no console"), "{err}");
}

#[test]
fn view_modify_and_delete_never_ask() {
    let place = Place::new();
    let file = place.file().display().to_string();
    let mut prompt = Scripted::new(Ok(Some("Alba".into())));
    for flag in ["-v", "-m", "-d"] {
        place.run(&[flag, &file], &mut prompt);
    }
    place.run(&["--author"], &mut prompt);
    assert_eq!(prompt.asked.get(), 0);
}

// ---- output streams ----

#[test]
fn help_on_a_closed_stdout_fails() {
    let var = |_: &str| None;
    let mut prompt = Scripted::new(Ok(None));
    let mut context = Context {
        var: &var,
        prompt: &mut prompt,
        editor: &mut NoEditor,
        screen: &mut NoScreen,
        program: &mut NoProgram,
        automatic_check: AutomaticCheck::Off,
    };
    let mut streams = Streams { out: Closed, err: Vec::new() };
    assert_eq!(run(["-h".to_owned()], &mut streams, &mut context), ExitCode::FAILURE);
}

#[test]
fn help_on_an_open_stdout_succeeds_and_writes_nothing_to_stderr() {
    let var = |_: &str| None;
    let mut prompt = Scripted::new(Ok(None));
    let mut context = Context {
        var: &var,
        prompt: &mut prompt,
        editor: &mut NoEditor,
        screen: &mut NoScreen,
        program: &mut NoProgram,
        automatic_check: AutomaticCheck::Off,
    };
    let mut streams = Streams { out: Vec::new(), err: Vec::new() };
    assert_eq!(run(Vec::<String>::new(), &mut streams, &mut context), ExitCode::SUCCESS);
    assert!(String::from_utf8(streams.out).expect("utf-8").starts_with("Usage:"));
    assert!(streams.err.is_empty());
}
