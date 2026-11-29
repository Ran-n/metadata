/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.826708
+ Revised: 	2026/11/29 20:09:34.631830
*/

//! Asking the forges: which build this is, where to ask, the keys to trust, and the check itself. Both forges are
//! asked at the same time on their own threads, so a slow one costs only its own wait and one can't hide a release.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use semver::Version;

use super::messages::UpdateError;
use crate::model::update::check::{self, Answer, Status};
use crate::model::update::overrides;
use crate::model::update::release::{ParseError, Release, parse_github, parse_gitlab};
use crate::model::update::schedule::{self, Checked};
use crate::model::update::signature::{self, PublicKey};
use crate::model::update::target::{self, APP, VERSION};
use crate::platform::http::{Http, Scheme};
use crate::platform::{self, FAMILY};

/// The whole check, both forges together, gets this long.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// The largest release answer read.
const ANSWER_CAP: u64 = 1024 * 1024;
/// Where the times of the last checks are kept, in the cache folder.
const STATE_FILE: &str = "last-update-check";

/// The target a release build was made for, compiled in by the release workflow.
const BUILT_FOR: Option<&str> = option_env!("METADATA_RELEASE_TARGET");

/// A forge to ask for the latest release.
#[derive(Clone)]
pub(in crate::app) struct Forge {
    pub name: &'static str,
    url: String,
    accept: &'static str,
    parse: fn(&str) -> Result<Release, ParseError>,
}

/// Everything a release build needs to check and update.
pub(in crate::app) struct Setup {
    pub target: &'static str,
    pub forges: Vec<Forge>,
    pub keys: Vec<PublicKey>,
    /// Downloads and the last check's time go here.
    pub dir: PathBuf,
    pub scheme: Scheme,
}

/// What kind of build this is.
pub(in crate::app) enum Build {
    Source,
    Release(Setup),
}

/// The build this is, read from what was compiled in and, in a debug build, the test overrides.
pub(in crate::app) fn build(var: &dyn Fn(&str) -> Option<String>) -> Result<Build, UpdateError> {
    let debug = |key| overrides::in_debug(var(key));
    let named = debug(overrides::RELEASE_TARGET).or_else(|| BUILT_FOR.map(str::to_owned));
    let Some(target) = named.as_deref().and_then(target::known) else { return Ok(Build::Source) };
    let test_key = debug(overrides::KEY);
    let keys = signature::trusted_keys(test_key.as_deref())
        .map_err(|error| UpdateError::Check(vec![format!("{}: {error}", overrides::KEY)]))?;
    let dir = debug(overrides::DIR).map(PathBuf::from).or_else(|| platform::cache_dir(var, FAMILY));
    let dir = dir.ok_or(UpdateError::NoCacheFolder)?;
    let (forges, scheme) = match debug(overrides::SOURCES) {
        Some(sources) => (forges_at(&sources), Scheme::PlainAllowed),
        None => (forges_at(&format!("{GITHUB}|{GITLAB}")), Scheme::HttpsOnly),
    };
    Ok(Build::Release(Setup { target, forges, keys, dir, scheme }))
}

/// Which build this is, as the About section says it: `the windows-x86_64 release build`, `built from source`.
pub(in crate::app) fn build_line(build: &Result<Build, UpdateError>) -> String {
    match build {
        Ok(Build::Release(setup)) => format!("the {} release build", setup.target),
        Ok(Build::Source) => "built from source".to_owned(),
        Err(error) => format!("a release build that can't check for updates: {error}"),
    }
}

const GITHUB: &str = "https://api.github.com/repos/Ran-n/metadata/releases/latest";
const GITLAB: &str = "https://gitlab.com/api/v4/projects/Ran-n%2Fmetadata/releases/permalink/latest";

/// GitHub then GitLab, at the two addresses in `urls` (`<github>|<gitlab>`).
fn forges_at(urls: &str) -> Vec<Forge> {
    let (github, gitlab) = urls.split_once('|').unwrap_or((urls, ""));
    vec![
        Forge { name: "GitHub", url: github.to_owned(), accept: "application/vnd.github+json", parse: parse_github },
        Forge { name: "GitLab", url: gitlab.to_owned(), accept: "application/json", parse: parse_gitlab },
    ]
}

/// The `User-Agent` every request sends: the program and its version, nothing else.
pub(in crate::app) fn user_agent() -> String {
    format!("{APP}/{VERSION}")
}

/// Asks every forge and decides; `skipped` is the version the user skipped. A check that got an answer is recorded.
pub(in crate::app) fn check(setup: &Setup, skipped: Option<&str>) -> Status {
    let answers = match Http::new(&user_agent(), CHECK_TIMEOUT, setup.scheme) {
        Ok(http) => ask_all(&setup.forges, &http),
        Err(error) => {
            setup.forges.iter().map(|forge| Answer { source: forge.name, result: Err(error.to_string()) }).collect()
        }
    };
    let running = Version::parse(VERSION).unwrap_or_else(|_| Version::new(0, 0, 0));
    let skipped = skipped.and_then(|skipped| Version::parse(skipped).ok());
    let status = check::decide(&running, setup.target, skipped.as_ref(), answers);
    if !matches!(status, Status::Failed(_)) {
        let now = platform::now_seconds();
        // a check that can't record its time is only checked again sooner
        drop(record(&setup.dir, |checked| Checked { success: Some(now), ..checked }));
    }
    status
}

/// Each forge's answer, in order, asked all at once; one that doesn't answer within the check's time has timed out.
fn ask_all(forges: &[Forge], http: &Http) -> Vec<Answer> {
    let (sender, receiver) = mpsc::channel();
    let mut results: Vec<Option<Result<Release, String>>> = vec![None; forges.len()];
    for (index, forge) in forges.iter().enumerate() {
        let (sender, forge, http) = (sender.clone(), forge.clone(), http.clone());
        // the receiver may have stopped waiting; then nobody needs the answer
        let worker = move || drop(sender.send((index, ask(&forge, &http))));
        if let Err(error) = thread::Builder::new().name(format!("{APP}-update")).spawn(worker) {
            results[index] = Some(Err(format!("the check couldn't start: {error}")));
        }
    }
    drop(sender);
    let deadline = Instant::now() + CHECK_TIMEOUT;
    // the time ran out, or a forge's thread ended without an answer (it crashed): either way it gave none in time
    while results.iter().any(Option::is_none) {
        let left = deadline.saturating_duration_since(Instant::now());
        let Ok((index, result)) = receiver.recv_timeout(left) else { break };
        results[index] = Some(result);
    }
    fill(&mut results, "no answer came in time");
    let timed_out = || Err("no answer came in time".to_owned());
    forges
        .iter()
        .zip(results)
        .map(|(forge, result)| Answer { source: forge.name, result: result.unwrap_or_else(timed_out) })
        .collect()
}

/// Gives every forge without an answer yet the reason `why`.
fn fill(results: &mut [Option<Result<Release, String>>], why: &str) {
    results.iter_mut().filter(|result| result.is_none()).for_each(|result| *result = Some(Err(why.to_owned())));
}

fn ask(forge: &Forge, http: &Http) -> Result<Release, String> {
    let bytes = http.get(&forge.url, forge.accept, ANSWER_CAP).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "the answer wasn't text".to_owned())?;
    (forge.parse)(&text).map_err(|error| error.to_string())
}

/// When checks last happened, as saved in `dir`; never, when nothing readable is saved.
pub(in crate::app) fn checked(dir: &Path) -> Checked {
    let saved = platform::read_if_present(&dir.join(STATE_FILE)).ok().flatten();
    saved.map(|bytes| schedule::parse(&String::from_utf8_lossy(&bytes))).unwrap_or_default()
}

/// Saves what `change` makes of the times saved in `dir`.
pub(in crate::app) fn record(dir: &Path, change: impl FnOnce(Checked) -> Checked) -> std::io::Result<()> {
    let text = schedule::render(change(checked(dir)));
    platform::replace_creating_folder(&dir.join(STATE_FILE), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_build_asks_github_then_gitlab_over_https_only() {
        let var = |key: &str| match key {
            "METADATA_RELEASE_TARGET" => Some("linux-x86_64".to_owned()),
            "LOCALAPPDATA" | "HOME" => Some("cache".to_owned()),
            _ => None,
        };
        let Ok(Build::Release(setup)) = build(&var) else { panic!("a release build") };
        let names: Vec<&str> = setup.forges.iter().map(|forge| forge.name).collect();
        assert_eq!(names, ["GitHub", "GitLab"]);
        assert_eq!((setup.forges[0].url.as_str(), setup.forges[1].url.as_str()), (GITHUB, GITLAB));
        assert_eq!((setup.scheme, setup.keys), (Scheme::HttpsOnly, signature::release_keys()));
    }

    #[test]
    fn an_unknown_target_is_a_build_from_source_and_a_bad_test_key_is_an_error() {
        let unknown = |key: &str| (key == "METADATA_RELEASE_TARGET").then(|| "plan9-mips".to_owned());
        assert!(matches!(build(&unknown), Ok(Build::Source)));
        let bad_key = |key: &str| match key {
            "METADATA_RELEASE_TARGET" => Some("linux-x86_64".to_owned()),
            "METADATA_UPDATE_KEY" => Some("nope".to_owned()),
            _ => None,
        };
        assert!(matches!(build(&bad_key), Err(UpdateError::Check(_))));
        assert_eq!(bad_key("HOME"), None);
        let nowhere = |key: &str| (key == "METADATA_RELEASE_TARGET").then(|| "linux-x86_64".to_owned());
        assert!(matches!(build(&nowhere), Err(UpdateError::NoCacheFolder)));
    }
}
