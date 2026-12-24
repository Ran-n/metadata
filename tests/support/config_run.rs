/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:23:10.679974
+ Revised: 	2026/12/24 19:29:59.430273
*/

//! Runs `app::run` in-process for the `--config` tests: a temporary settings folder, a scripted editor, scripted
//! answers and the real settings screen on a test backend fed scripted keys, and what the run printed and did.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use metadata::app::{AutomaticCheck, Context, Download, Editor, Program, Prompt, Replaced, Streams, run};
use metadata::cli::form::{Form, Key};
use metadata::cli::tui::{Save, SettingsScreen, run_loop};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;

/// What the scripted editor does on each opening, in order.
pub enum Step {
    /// Saves this text and closes.
    Save(&'static str),
    /// Closes without saving.
    Close,
    /// Deletes the file it was given.
    Delete,
    /// Fails to start.
    Fail,
}

/// Plays its steps, one per opening, and keeps what it was given.
pub struct Scripted {
    steps: VecDeque<Step>,
    pub commands: Vec<String>,
    pub opened_with: Vec<String>,
}

impl Editor for Scripted {
    fn edit(&mut self, command: &str, file: &Path) -> io::Result<()> {
        self.commands.push(command.to_owned());
        self.opened_with.push(fs::read_to_string(file)?);
        match self.steps.pop_front().expect("a step for each opening") {
            Step::Save(text) => fs::write(file, text),
            Step::Close => Ok(()),
            Step::Delete => fs::remove_file(file),
            Step::Fail => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }
}

/// Answers each question with the next answer and keeps the questions.
pub struct Answers {
    answers: VecDeque<Option<&'static str>>,
    pub questions: Vec<String>,
}

impl Prompt for Answers {
    fn ask(&mut self, question: &str) -> io::Result<Option<String>> {
        self.questions.push(question.to_owned());
        Ok(self.answers.pop_front().expect("an answer for each question").map(str::to_owned))
    }
}

/// A program no settings test replaces.
pub struct NoProgram;

impl Program for NoProgram {
    fn replace_with(&mut self, _: &Download) -> Result<Replaced, (PathBuf, io::Error)> {
        Err((PathBuf::from("none"), io::Error::other("no program is replaced in these tests")))
    }
}

/// What happens next while the settings screen is open.
pub enum Press {
    Key(Key),
    /// Something else writes this text to the settings file.
    Overwrite(&'static str),
}

/// The real screen loop on an 80×30 test backend (tall enough for the About section), fed scripted presses; keeps the last frame drawn and the form as
/// it ended.
pub struct Screen {
    presses: VecDeque<Press>,
    settings: PathBuf,
    pub opened: bool,
    pub last_frame: String,
    pub form: Option<Form>,
}

impl SettingsScreen for Screen {
    fn edit(&mut self, form: Form, save: Save<'_>) -> io::Result<()> {
        self.opened = true;
        let mut terminal = Terminal::new(TestBackend::new(80, 30)).expect("a test terminal");
        let (presses, settings) = (&mut self.presses, &self.settings);
        let mut next = || match presses.pop_front() {
            Some(Press::Key(key)) => Ok(Some(key)),
            Some(Press::Overwrite(text)) => fs::write(settings, text).map(|()| None),
            None => Err(io::Error::other("the test ran out of keys")),
        };
        self.form = Some(run_loop(&mut terminal, form, save, &mut next)?);
        self.last_frame = frame_text(terminal.backend());
        Ok(())
    }
}

/// The test backend's screen as text, one line per row, trailing blanks removed.
pub fn frame_text(backend: &TestBackend) -> String {
    let buffer = backend.buffer();
    let width = usize::from(buffer.area.width);
    let symbols: Vec<&str> = buffer.content.iter().map(ratatui::buffer::Cell::symbol).collect();
    symbols.chunks(width).map(|row| format!("{}\n", row.concat().trim_end())).collect()
}

/// What the editor does, what the user answers and what they press on the screen, in order.
#[derive(Default)]
pub struct Script {
    pub steps: Vec<Step>,
    pub answers: Vec<Option<&'static str>>,
    pub presses: Vec<Press>,
}

/// What a run printed and did.
pub struct Ran {
    pub code: ExitCode,
    pub out: String,
    pub err: String,
    pub editor: Scripted,
    pub prompt: Answers,
    pub screen: Screen,
}

/// A temporary folder for the settings file, which doesn't exist until a test writes it.
pub struct Place {
    dir: TempDir,
}

impl Place {
    pub fn new() -> Self {
        Self { dir: tempfile::tempdir().expect("a temporary folder") }
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.path().join("settings").join("config.toml")
    }

    pub fn draft(&self) -> PathBuf {
        self.dir.path().join("settings").join("config.edit.toml")
    }

    pub fn write_settings(&self, text: &str) {
        fs::create_dir_all(self.dir.path().join("settings")).expect("the folder is made");
        fs::write(self.settings(), text).expect("the settings are written");
    }

    pub fn read_settings(&self) -> Option<String> {
        fs::read_to_string(self.settings()).ok()
    }

    /// `metadata <args>` in-process, with `METADATA_CONFIG` and the given extra variables set.
    pub fn run(&self, args: &[&str], vars: &[(&str, &str)], script: Script) -> Ran {
        let settings = self.settings().display().to_string();
        let vars: Vec<(String, String)> = vars.iter().map(|(key, value)| ((*key).into(), (*value).into())).collect();
        let var = move |key: &str| match key {
            "METADATA_CONFIG" => Some(settings.clone()),
            _ => vars.iter().find(|(name, _)| name == key).map(|(_, value)| value.clone()),
        };
        let mut editor = Scripted { steps: script.steps.into(), commands: Vec::new(), opened_with: Vec::new() };
        let mut prompt = Answers { answers: script.answers.into(), questions: Vec::new() };
        let mut streams = Streams { out: Vec::new(), err: Vec::new() };
        let presses = script.presses.into();
        let mut screen =
            Screen { presses, settings: self.settings(), opened: false, last_frame: String::new(), form: None };
        let mut context = Context {
            var: &var,
            prompt: &mut prompt,
            editor: &mut editor,
            screen: &mut screen,
            program: &mut NoProgram,
            automatic_check: AutomaticCheck::Off,
        };
        let code = run(args.iter().map(|arg| (*arg).to_owned()), &mut streams, &mut context);
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("utf-8");
        Ran { code, out: text(streams.out), err: text(streams.err), editor, prompt, screen }
    }

    pub fn show(&self, vars: &[(&str, &str)]) -> Ran {
        self.run(&["--config"], vars, Script::default())
    }

    pub fn edit(&self, steps: Vec<Step>, answers: Vec<Option<&'static str>>) -> Ran {
        self.run(&["--config", "edit", "text"], &[], Script { steps, answers, presses: Vec::new() })
    }

    /// `--config edit` with the editor the settings choose, pressing `presses` on the screen.
    pub fn edit_on_screen(&self, presses: Vec<Press>) -> Ran {
        self.run(&["--config", "edit"], &[], Script { presses, ..Script::default() })
    }
}
