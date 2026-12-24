/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 19:29:51.951043
+ Revised: 	2026/12/24 23:06:58.824239
*/

//! Both halves of an administrator's update on scratch files, without administrator rights: the helper is called
//! directly, and stands in for the elevated run.

use std::cell::RefCell;
use std::fs;

use tempfile::TempDir;

use super::*;
use crate::model::update::signature::{SecretKey, public_of};

const TARGET: &str = "windows-x86_64";
const SECRET: SecretKey = [21; 32];
const STRANGER: SecretKey = [22; 32];

/// A scratch program, and a download with its signature in a folder of its own.
struct Scene {
    dir: TempDir,
    download: PathBuf,
}

impl Scene {
    /// A download of `bytes`, signed by `secret` with `comment` as its statement.
    fn signed(secret: &SecretKey, bytes: &[u8], comment: &str) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let download = dir.path().join("updates").join(format!("{PREFIX}1-0"));
        fs::create_dir(dir.path().join("updates")).expect("a folder");
        fs::write(dir.path().join("metadata.exe"), b"old").expect("written");
        fs::write(&download, bytes).expect("written");
        let signature = minisign::write(secret, &hashes::of(bytes).blake2b, comment).expect("signed");
        fs::write(signature_of(&download), signature).expect("written");
        Self { dir, download }
    }

    fn genuine(version: &str) -> Self {
        Self::signed(&SECRET, b"new", &comment(version, &asset_name(version, TARGET), b"new"))
    }

    fn exe(&self) -> PathBuf {
        self.dir.path().join("metadata.exe")
    }

    fn program(&self) -> Vec<u8> {
        fs::read(self.exe()).expect("the program is there")
    }

    fn reason(&self) -> Option<String> {
        fs::read_to_string(reason_of(&self.exe())).ok()
    }

    /// Runs the administrator's half as version 1.0.0; every record and removal succeeds.
    fn help(&self) -> u8 {
        self.help_with(&System { record: &|_, _| Ok(true), delete_later: &|_| Ok(()) })
    }

    fn help_with(&self, system: &System<'_>) -> u8 {
        help(&self.download, &self.exe(), system)
    }

    /// Refused with this reason, the program untouched and no copy left beside it.
    fn assert_refused(&self, why: &str) {
        assert_eq!((self.help(), self.program()), (FAILED, b"old".to_vec()), "{why}");
        assert_eq!(self.reason().as_deref(), Some(why));
        let left = fs::read_dir(self.dir.path()).expect("the folder").count();
        assert_eq!(left, 3, "the program, the reason and the downloads");
        assert_eq!(self.downloads(), 2, "the download and its signature");
    }

    /// How many files the download's folder holds.
    fn downloads(&self) -> usize {
        fs::read_dir(self.dir.path().join("updates")).expect("the folder").count()
    }
}

fn help(download: &Path, exe: &Path, system: &System<'_>) -> u8 {
    let keys = [public_of(&SECRET)];
    helper(download, exe, &Trust { keys: &keys, running: Version::new(1, 0, 0), target: TARGET }, system)
}

fn comment(version: &str, file: &str, bytes: &[u8]) -> String {
    minisign::statement(version, file, &hashes::of(bytes).blake3)
}

#[test]
fn a_signed_newer_download_replaces_the_program_and_corrects_its_record() {
    let scene = Scene::genuine("1.1.0");
    let (recorded, removed) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let system = System {
        record: &|exe, version| {
            recorded.borrow_mut().push((exe.to_owned(), version.to_owned()));
            Ok(true)
        },
        delete_later: &|old| {
            removed.borrow_mut().push(fs::read(old)?);
            Ok(())
        },
    };
    assert_eq!(scene.help_with(&system), DONE);
    assert_eq!((scene.program(), scene.reason()), (b"new".to_vec(), None));
    assert_eq!(*recorded.borrow(), [(scene.exe(), "1.1.0".to_owned())]);
    assert_eq!(*removed.borrow(), [b"old".to_vec()], "the old program goes later");
}

#[test]
fn what_is_not_a_newer_signed_program_for_this_system_is_refused() {
    let name = asset_name("1.1.0", TARGET);
    Scene::signed(&STRANGER, b"new", &comment("1.1.0", &name, b"new"))
        .assert_refused("the signature isn't made by a release key");
    let other = "the signature is for another file";
    Scene::signed(&SECRET, b"new", &comment("1.1.0", &asset_name("1.1.0", "linux-x86_64"), b"new"))
        .assert_refused(other);
    Scene::signed(&SECRET, b"new", &comment("1.2.0", &name, b"new")).assert_refused(other);
    Scene::signed(&SECRET, b"new", "something else").assert_refused(other);
    Scene::genuine("1.0.0").assert_refused("version 1.0.0 isn't newer than this one");
    Scene::genuine("0.9.0").assert_refused("version 0.9.0 isn't newer than this one");
}

#[test]
fn a_download_changed_after_it_was_checked_is_refused() {
    let scene = Scene::genuine("1.1.0");
    fs::write(&scene.download, b"evil").expect("written");
    scene.assert_refused("the download changed after it was checked");
    let comment = comment("1.1.0", &asset_name("1.1.0", TARGET), b"new");
    let other = minisign::write(&SECRET, &hashes::of(b"other").blake2b, &comment).expect("signed");
    let scene = Scene::genuine("1.1.0");
    fs::write(signature_of(&scene.download), other).expect("written");
    scene.assert_refused("the signature doesn't match the file");
}

#[test]
fn a_path_that_is_not_a_download_is_refused_with_nothing_written_beside_it() {
    let missing = "the signature can't be read: ";
    let scene = Scene::genuine("1.1.0");
    let system = System { record: &|_, _| Ok(true), delete_later: &|_| Ok(()) };
    let other = scene.download.with_file_name("other");
    fs::rename(&scene.download, &other).expect("renamed");
    let gone = scene.download.with_file_name(format!("{PREFIX}2-0"));
    for (path, why) in [
        (&other, "it isn't a download"),
        (&scene.download, "the download can't be read: "),
        (&gone, missing),
        (&scene.dir.path().to_owned(), "it isn't a download"),
    ] {
        assert_eq!(help(path, &scene.exe(), &system), FAILED, "{}", path.display());
        assert!(scene.reason().is_some_and(|said| said.starts_with(why)), "{:?}", scene.reason());
        assert_eq!(scene.downloads(), 2, "nothing written beside the download");
    }
    assert_eq!(scene.program(), b"old");
}

#[test]
fn a_missing_signature_is_refused() {
    let scene = Scene::genuine("1.1.0");
    fs::remove_file(signature_of(&scene.download)).expect("removed");
    assert_eq!(scene.help(), FAILED);
    assert!(scene.reason().is_some_and(|why| why.starts_with("the signature can't be read: ")));
}

#[test]
fn what_fails_after_the_swap_is_a_note_on_a_done_update() {
    let scene = Scene::genuine("1.1.0");
    let failed = || io::Error::other("busy");
    let system = System { record: &|_, _| Err(failed()), delete_later: &|_| Err(failed()) };
    assert_eq!((scene.help_with(&system), scene.program()), (DONE_WITH_NOTE, b"new".to_vec()));
    let why = scene.reason().expect("a reason");
    assert!(why.starts_with("the installed-app list still shows the old version: busy; the old copy "), "{why}");
}

/// What the user's half is given for the scene's download.
fn verified(scene: &Scene) -> Download {
    let signature = fs::read_to_string(signature_of(&scene.download)).expect("the signature");
    fs::remove_file(signature_of(&scene.download)).expect("removed");
    let blake3 = hashes::of(b"new").blake3;
    Download { path: scene.download.clone(), version: "1.1.0".into(), blake3, signature }
}

#[test]
fn the_two_halves_replace_the_program_and_leave_nothing_beside_the_download() {
    let scene = Scene::genuine("1.1.0");
    let new = verified(&scene);
    let run = |exe: &Path, arguments: &[String]| {
        assert_eq!((exe, arguments[0].as_str(), arguments.len()), (scene.exe().as_path(), FLAG, 2));
        let system = System { record: &|_, _| Err(io::Error::other("denied")), delete_later: &|_| Ok(()) };
        Ok(u32::from(help(Path::new(&arguments[1]), exe, &system)))
    };
    let replaced = replace(&scene.exe(), &new, &run).expect("replaced");
    assert_eq!(replaced.notes, ["note: the installed-app list still shows the old version: denied"]);
    assert_eq!(scene.program(), b"new");
    assert_eq!(scene.downloads(), 1, "the signature is gone again");
}

#[test]
fn an_earlier_runs_reason_is_not_taken_for_this_ones() {
    let scene = Scene::genuine("1.1.0");
    fs::write(reason_of(&scene.exe()), "from before").expect("written");
    assert_eq!((scene.help(), scene.reason()), (DONE, None));
}

#[test]
fn a_no_to_the_prompt_and_other_failures_say_so() {
    let scene = Scene::genuine("1.1.0");
    let new = verified(&scene);
    let why = |run: Run<'_>| replace(&scene.exe(), &new, run).expect_err("not replaced").to_string();
    assert_eq!(why(&|_, _| Err(io::Error::from_raw_os_error(1223))), "administrator permission wasn't given");
    assert!(why(&|_, _| Err(io::Error::other("no"))).starts_with("the administrator's run couldn't start: no"));
    assert_eq!(why(&|_, _| Ok(1)), "the administrator's run left no reason");
    assert_eq!(why(&|_, _| Ok(2)), "the administrator's run ended with code 2");
    let left = |_: &Path, _: &[String]| {
        fs::write(reason_of(&scene.exe()), "bad\u{1b}[2J\nnews")?;
        Ok(1)
    };
    assert_eq!(why(&left), "bad [2J news", "nothing a terminal would act on");
    assert_eq!(scene.program(), b"old");
}
