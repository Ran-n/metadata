/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:11.188842
+ Revised: 	2026/11/29 20:44:53.168865
*/

//! The binary in a real pseudo-terminal (ConPTY on Windows), started as a user would start it and driven by real key
//! presses: the settings screen, and the question for the author on the first `-c`.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::{fs, io};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

/// How long a run may take before the test gives up on it.
const PATIENCE: Duration = Duration::from_secs(20);
/// A terminal's answer to "where is the cursor" (`ESC[6n`).
const CURSOR_AT_TOP_LEFT: &str = "\u{1b}[1;1R";
/// The pause before each key, so the screen has drawn and is reading.
const BETWEEN_KEYS: Duration = Duration::from_millis(300);

/// Runs `metadata <args>` in a pseudo-terminal with its settings at `settings`, types `keys` one by one, and returns
/// the exit code and everything it drew.
fn run_in_terminal(args: &[&str], settings: &Path, keys: &[&str]) -> (u32, String) {
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_metadata"));
    command.args(args);
    command.env("METADATA_CONFIG", settings);
    command.env_remove("METADATA_AUTHOR");
    run_command(command, keys)
}

/// Runs `command` in a pseudo-terminal, types `keys` one by one, and returns the exit code and everything it drew.
fn run_command(command: CommandBuilder, keys: &[&str]) -> (u32, String) {
    let pty = native_pty_system().openpty(PtySize { rows: 24, cols: 100, ..PtySize::default() }).expect("a pty");
    let mut child = pty.slave.spawn_command(command).expect("metadata starts");
    drop(pty.slave);
    let output = drain(pty.master.try_clone_reader().expect("a reader"));
    let mut writer = pty.master.take_writer().expect("a writer");
    // ConPTY starts by asking the terminal where its cursor is, and waits for the answer: top left. A Unix
    // terminal asks nothing, and an answer sent there would be read as typed text.
    if cfg!(windows) {
        writer.write_all(CURSOR_AT_TOP_LEFT.as_bytes()).expect("the answer is sent");
    }
    for key in keys {
        thread::sleep(BETWEEN_KEYS);
        writer.write_all(key.as_bytes()).and_then(|()| writer.flush()).expect("the key is typed");
    }
    let mut killer = child.clone_killer();
    let (done, finished) = mpsc::channel();
    thread::spawn(move || done.send(child.wait()));
    let Ok(waited) = finished.recv_timeout(PATIENCE) else {
        // a hung screen is killed, so the failing test ends instead of hanging too
        let killed = killer.kill();
        panic!("metadata didn't quit within {PATIENCE:?} (killed: {killed:?})");
    };
    let status = waited.expect("an exit status");
    drop((writer, pty.master));
    (status.exit_code(), output.recv_timeout(PATIENCE).unwrap_or_default())
}

/// Reads everything the terminal shows, on its own thread so the program never blocks on a full pipe.
fn drain(mut reader: Box<dyn Read + Send>) -> mpsc::Receiver<String> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut chunk = [0; 4096];
        while let Ok(read @ 1..) = reader.read(&mut chunk) {
            bytes.extend_from_slice(&chunk[..read]);
            let _ignored = send.send(String::from_utf8_lossy(&bytes).into_owned());
        }
    });
    let (last, latest) = mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        while let Ok(newer) = receive.recv() {
            text = newer;
        }
        let _ignored = last.send(text);
    });
    latest
}

fn settings_in(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("config.toml")
}

#[test]
fn q_quits_the_screen_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (code, drawn) = run_in_terminal(&["--config", "edit"], &settings_in(&dir), &["q"]);
    assert_eq!(code, 0, "{drawn}");
    assert!(drawn.contains("metadata settings"), "{drawn}");
    assert!(!settings_in(&dir).exists());
}

#[test]
fn keys_typed_in_the_terminal_change_and_save_the_settings() -> io::Result<()> {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let settings = settings_in(&dir);
    fs::write(&settings, "author = \"Alba\"\n")?;
    // down to repo_git_identity, switch it, Ctrl+S, quit
    let (code, drawn) =
        run_in_terminal(&["--config", "edit"], &settings, &["\u{1b}[B", "\u{1b}[B", "\r", "\u{13}", "q"]);
    assert_eq!(code, 0, "{drawn}");
    assert_eq!(fs::read_to_string(&settings)?, "author = \"Alba\"\nrepo_git_identity = true\n");
    Ok(())
}

#[test]
fn the_first_create_asks_for_the_author_in_the_terminal() -> io::Result<()> {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let file = dir.path().join("a.sh");
    fs::write(&file, "echo hi\n")?;
    let file_arg = file.display().to_string();
    let (code, drawn) = run_in_terminal(&["-c", &file_arg], &settings_in(&dir), &["Alba <a@example.com>\r"]);
    assert_eq!(code, 0, "{drawn}");
    assert!(drawn.contains("Author (Name <email>):"), "{drawn}");
    let created = fs::read_to_string(&file)?;
    assert!(created.contains("#+ Authors: \tAlba <a@example.com>\n"), "{created:?}\n{drawn}");
    assert_eq!(fs::read_to_string(settings_in(&dir))?.lines().last(), Some("author = \"Alba <a@example.com>\""));
    Ok(())
}

#[test]
fn a_secret_key_typed_at_the_prompt_is_not_shown_and_is_used() {
    let secret = "0d".repeat(32);
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_metadata-sign"));
    command.args(["public", "-"]);
    let (code, drawn) = run_command(command, &["x", "\u{7f}", &secret, "\r"]);
    assert_eq!(code, 0, "{drawn}");
    assert!(drawn.contains("Secret key (not shown): "), "{drawn}");
    assert!(!drawn.contains(&secret), "the key is never shown");
    let public = metadata::model::update::signature::public_of(&[0x0d; 32]);
    assert!(drawn.contains(&metadata::model::update::signature::hex(&public)), "{drawn}");
}

#[test]
fn escape_at_the_key_prompt_gives_up() {
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_metadata-sign"));
    command.args(["public", "-"]);
    let (code, drawn) = run_command(command, &["ab", "\u{1b}"]);
    assert_eq!(code, 1, "{drawn}");
    assert!(drawn.contains("cannot read the key: cancelled"), "{drawn}");
}
