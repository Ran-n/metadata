/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.506737
+ Revised: 	2026/12/24 19:30:00.602222
*/

//! Runs `app::run` in-process as a release build against the fixture release server: a test release key, a scratch
//! program that an update replaces, a temporary settings file and download folder, and scripted answers.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use metadata::app::{AutomaticCheck, Context, Download, Editor, Program, Prompt, Replaced, Streams, run};
use metadata::cli::form::Form;
use metadata::cli::tui::{Save, SettingsScreen};
use metadata::model::update::signature::{self, hashes, minisign};
use metadata::model::update::target::{asset_name, checksum_name, signature_name};
use metadata::platform::install;
use tempfile::TempDir;

use super::release_server::{Reply, Server};

/// The system the fixture builds act as.
pub const TARGET: &str = "linux-x86_64";
/// The release key the fixture signs with, and a stranger's.
pub const SECRET: [u8; 32] = [11; 32];
pub const STRANGER: [u8; 32] = [12; 32];
/// What the scratch program holds before an update.
pub const OLD_PROGRAM: &[u8] = b"the old program";

/// The server path of a release file.
pub fn file_path(name: &str) -> String {
    format!("/download/{name}")
}

/// A release's three files as the fixture publishes them, each of which a test can spoil.
pub struct Files {
    pub binary: Vec<u8>,
    pub checksum: String,
    pub signature: Option<String>,
}

impl Files {
    /// A genuine release `version` of `binary`, signed with [`SECRET`].
    pub fn genuine(version: &str, binary: &[u8]) -> Self {
        Self::signed_by(&SECRET, version, binary)
    }

    pub fn signed_by(secret: &[u8; 32], version: &str, binary: &[u8]) -> Self {
        let hashes = hashes::of(binary);
        let comment = minisign::statement(version, &asset_name(version, TARGET), &hashes.blake3);
        let signature = minisign::write(secret, &hashes.blake2b, &comment).expect("signed");
        Self { binary: binary.to_vec(), checksum: format!("{}  file\n", hashes.blake3), signature: Some(signature) }
    }
}

/// A temporary settings file, download folder and scratch program, and the server.
pub struct Place {
    dir: TempDir,
    pub server: Server,
}

/// What a run printed and did.
pub struct Ran {
    pub code: ExitCode,
    pub out: String,
    pub err: String,
    pub questions: Vec<String>,
}

impl Place {
    pub fn new() -> Self {
        let place = Self { dir: tempfile::tempdir().expect("a temporary folder"), server: Server::start() };
        fs::write(place.program(), OLD_PROGRAM).expect("the scratch program is written");
        place
    }

    pub fn program(&self) -> PathBuf {
        self.dir.path().join("metadata-scratch.exe")
    }

    pub fn downloads(&self) -> PathBuf {
        self.dir.path().join("cache").join("updates")
    }

    pub fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.path().join("config.toml")
    }

    /// Publishes `files` as release `version` on both forges.
    pub fn publish(&self, version: &str, files: &Files) {
        let name = asset_name(version, TARGET);
        self.server.route(&file_path(&name), Reply::ok(files.binary.clone()));
        self.server.route(&file_path(&checksum_name(&name)), Reply::ok(files.checksum.clone()));
        let mut names = vec![name.clone(), checksum_name(&name)];
        if let Some(signature) = &files.signature {
            self.server.route(&file_path(&signature_name(&name)), Reply::ok(signature.clone()));
            names.push(signature_name(&name));
        }
        self.server.route("/github", Reply::ok(self.github_json(version, &names)));
        self.server.route("/gitlab", Reply::ok(self.gitlab_json(version, &names)));
    }

    pub fn github_json(&self, version: &str, names: &[String]) -> String {
        let assets: Vec<String> = names
            .iter()
            .map(|name| {
                format!(r#"{{"name": "{name}", "browser_download_url": "{}"}}"#, self.server.url(&file_path(name)))
            })
            .collect();
        let page = self.server.url("/page");
        format!(r#"{{"tag_name": "v{version}", "html_url": "{page}", "assets": [{}]}}"#, assets.join(", "))
    }

    pub fn gitlab_json(&self, version: &str, names: &[String]) -> String {
        let links: Vec<String> = names
            .iter()
            .map(|name| format!(r#"{{"name": "{name}", "direct_asset_url": "{}"}}"#, self.server.url(&file_path(name))))
            .collect();
        let page = self.server.url("/page");
        format!(
            r#"{{"tag_name": "v{version}", "_links": {{"self": "{page}"}}, "assets": {{"links": [{}]}}}}"#,
            links.join(", ")
        )
    }

    /// The overrides that make the in-process run a release build against this place.
    pub fn vars(&self) -> Vec<(String, String)> {
        let key = signature::hex(&signature::public_of(&SECRET));
        let sources = format!("{}|{}", self.server.url("/github"), self.server.url("/gitlab"));
        [
            ("METADATA_CONFIG", self.settings().display().to_string()),
            ("METADATA_RELEASE_TARGET", TARGET.to_owned()),
            ("METADATA_UPDATE_SOURCES", sources),
            ("METADATA_UPDATE_KEY", key),
            ("METADATA_UPDATE_DIR", self.cache().display().to_string()),
            ("METADATA_AUTHOR", "Alba <alba@example.com>".to_owned()),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
    }

    /// `metadata <args>` in-process with the overrides, `answers` to any question, and the daily check as given.
    pub fn run_with(&self, args: &[&str], answers: Vec<Option<&'static str>>, check: AutomaticCheck) -> Ran {
        self.execute(Request { args, answers, check, vars: self.vars() })
    }

    pub fn run(&self, args: &[&str], answers: Vec<Option<&'static str>>) -> Ran {
        self.run_with(args, answers, AutomaticCheck::Off)
    }

    /// `metadata <args>` with exactly `vars`, asking nothing and no daily check.
    pub fn run_vars(&self, args: &[&str], vars: Vec<(String, String)>) -> Ran {
        self.execute(Request { args, answers: Vec::new(), check: AutomaticCheck::Off, vars })
    }

    fn execute(&self, request: Request<'_>) -> Ran {
        let vars = request.vars;
        let var = |key: &str| vars.iter().find(|(name, _)| name == key).map(|(_, value)| value.clone());
        let mut prompt = Answers { answers: request.answers.into(), questions: Vec::new() };
        let mut program = Scratch { path: self.program() };
        let mut streams = Streams { out: Vec::new(), err: Vec::new() };
        let mut context = Context {
            var: &var,
            prompt: &mut prompt,
            editor: &mut NoEditor,
            screen: &mut NoScreen,
            program: &mut program,
            automatic_check: request.check,
        };
        let code = run(request.args.iter().map(|arg| (*arg).to_owned()), &mut streams, &mut context);
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("utf-8");
        Ran { code, out: text(streams.out), err: text(streams.err), questions: prompt.questions }
    }
    /// The scratch program's bytes now.
    pub fn program_bytes(&self) -> Vec<u8> {
        fs::read(self.program()).expect("the scratch program is there")
    }

    /// The files left in the download folder.
    pub fn leftovers(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.downloads()) else { return Vec::new() };
        entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect()
    }
}

/// One in-process run.
struct Request<'a> {
    args: &'a [&'a str],
    answers: Vec<Option<&'static str>>,
    check: AutomaticCheck,
    vars: Vec<(String, String)>,
}

/// A scratch file standing in for the running program: the same swap as the real one, then the old copy deleted.
struct Scratch {
    path: PathBuf,
}

impl Program for Scratch {
    fn replace_with(&mut self, new: &Download) -> Result<Replaced, (PathBuf, io::Error)> {
        let old = install::swap_in(&new.path, &self.path, &|copy| new.check(copy))
            .map_err(|error| (self.path.clone(), error))?;
        install::remove_file(&old).map_err(|error| (old, error))?;
        Ok(Replaced::default())
    }
}

struct Answers {
    answers: VecDeque<Option<&'static str>>,
    questions: Vec<String>,
}

impl Prompt for Answers {
    fn ask(&mut self, question: &str) -> io::Result<Option<String>> {
        self.questions.push(question.to_owned());
        Ok(self.answers.pop_front().expect("an answer for each question").map(str::to_owned))
    }
}

struct NoEditor;

impl Editor for NoEditor {
    fn edit(&mut self, _: &str, _: &Path) -> io::Result<()> {
        Err(io::Error::other("no editor in these tests"))
    }
}

struct NoScreen;

impl SettingsScreen for NoScreen {
    fn edit(&mut self, _: Form, _: Save<'_>) -> io::Result<()> {
        Err(io::Error::other("no screen in these tests"))
    }
}
