// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 19:25:50.433500
//+ Revised: 	2026/11/28 19:51:07.876526
// -----------------------------------------------------------------------------

//! The repository's own git identity: the `repo_git_identity` setting, and the binary using it ahead of the saved
//! author. Repositories here are hand-made `.git/config` files, so git needn't be installed.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use metadata::model::author::{Origin, Sources, resolve};
use metadata::model::config::{self, Switch};
use predicates::str::contains;
use tempfile::TempDir;

// ---- the setting ----

#[test]
fn the_setting_is_off_unless_turned_on() {
    assert_eq!(config::repo_git_identity(""), Ok(Switch::Off));
    assert_eq!(config::repo_git_identity("repo_git_identity = true # mine\n"), Ok(Switch::On));
    assert_eq!(config::repo_git_identity("repo_git_identity = false\n"), Ok(Switch::Off));
    let bad = config::repo_git_identity("\nrepo_git_identity = yes\n").expect_err("yes isn't a boolean");
    assert_eq!(bad.to_string(), "line 2 should read repo_git_identity = true (or false)");
}

#[test]
fn setting_it_keeps_the_author_line() {
    let text = config::with_repo_git_identity("author = \"A\"\n", Switch::On);
    assert_eq!(text, "author = \"A\"\nrepo_git_identity = true\n");
    assert_eq!(config::with_repo_git_identity(&text, Switch::Off), "author = \"A\"\nrepo_git_identity = false\n");
}

#[test]
fn the_repository_comes_after_the_variable_and_before_the_settings() {
    let all = Sources { variable: Some("V".into()), repository: Some("R".into()), settings: Some("S".into()) };
    assert_eq!(resolve(&all), Some(("V".into(), Origin::Variable)));
    let no_variable = Sources { variable: None, ..all.clone() };
    assert_eq!(resolve(&no_variable), Some(("R".into(), Origin::Repository)));
    let settings_only = Sources { repository: Some(" ".into()), ..no_variable };
    assert_eq!(resolve(&settings_only), Some(("S".into(), Origin::Settings)));
}

// ---- the binary ----

/// A folder with the settings file and a hand-made repository `repo/` holding `repo/src/a.sh`.
struct Place {
    dir: TempDir,
}

impl Place {
    fn new(user: &str) -> Self {
        let place = Self { dir: tempfile::tempdir().expect("a temporary folder") };
        fs::create_dir_all(place.repo().join(".git")).expect("the .git folder is made");
        fs::create_dir_all(place.repo().join("src")).expect("the src folder is made");
        fs::write(place.repo().join(".git").join("config"), format!("[core]\n\tbare = false\n{user}"))
            .expect("the git config is written");
        fs::write(place.file(), "echo hi\n").expect("the test file is written");
        place
    }

    fn repo(&self) -> PathBuf {
        self.dir.path().join("repo")
    }

    fn file(&self) -> PathBuf {
        self.repo().join("src").join("a.sh")
    }

    fn metadata(&self) -> Command {
        let mut command = Command::cargo_bin("metadata").expect("the metadata binary is built");
        command.env_remove("METADATA_AUTHOR").env("METADATA_CONFIG", self.dir.path().join("config.toml"));
        command
    }

    fn settings(&self, text: &str) {
        fs::write(self.dir.path().join("config.toml"), text).expect("the settings are written");
    }

    fn created_author(&self, file: &Path) -> String {
        self.metadata().arg("-c").arg(file).assert().success();
        let text = fs::read_to_string(file).expect("readable");
        text.lines().find_map(|line| line.strip_prefix("#+ Authors: \t")).expect("an Authors line").to_owned()
    }
}

const LAGO: &str = "[user]\n\tname = Lago Abad\n\temail = lago@example.com\n";

#[test]
fn turned_on_the_repositorys_identity_is_used() {
    let place = Place::new(LAGO);
    place.settings("author = \"Alba\"\n");
    place.metadata().args(["--repo-git-identity", "on"]).assert().success().stdout(contains("repository's own git"));
    assert_eq!(place.created_author(&place.file()), "Lago Abad <lago@example.com>");
}

#[test]
fn turned_off_or_never_set_the_saved_author_is_used() {
    for settings in ["author = \"Alba\"\n", "author = \"Alba\"\nrepo_git_identity = false\n"] {
        let place = Place::new(LAGO);
        place.settings(settings);
        assert_eq!(place.created_author(&place.file()), "Alba", "{settings:?}");
    }
}

#[test]
fn a_repository_without_a_user_falls_back_to_the_saved_author() {
    let place = Place::new("");
    place.settings("author = \"Alba\"\nrepo_git_identity = true\n");
    assert_eq!(place.created_author(&place.file()), "Alba");
}

#[test]
fn a_file_outside_any_repository_gets_the_saved_author() {
    let place = Place::new(LAGO);
    place.settings("author = \"Alba\"\nrepo_git_identity = true\n");
    let outside = place.dir.path().join("b.sh");
    fs::write(&outside, "echo hi\n").expect("written");
    assert_eq!(place.created_author(&outside), "Alba");
}

#[test]
fn a_worktree_gitdir_file_reads_its_main_repository() {
    let place = Place::new(LAGO);
    place.settings("repo_git_identity = true\n");
    let worktree = place.dir.path().join("worktree");
    let admin = place.repo().join(".git").join("worktrees").join("w");
    fs::create_dir_all(&admin).expect("the worktree folder is made");
    fs::write(admin.join("commondir"), "../..\n").expect("written");
    fs::create_dir_all(&worktree).expect("the worktree is made");
    fs::write(worktree.join(".git"), format!("gitdir: {}\n", admin.display())).expect("written");
    let file = worktree.join("c.sh");
    fs::write(&file, "echo hi\n").expect("written");
    assert_eq!(place.created_author(&file), "Lago Abad <lago@example.com>");
}

#[test]
fn author_names_the_repository_as_the_source() {
    let place = Place::new(LAGO);
    place.settings("author = \"Alba\"\nrepo_git_identity = true\n");
    let shown = place.metadata().arg("--author").arg(place.file()).assert().success();
    shown.stdout("Lago Abad <lago@example.com>  (from the repository's git config)\n");
    let folder = place.metadata().arg("--author").arg(place.repo()).assert().success();
    folder.stdout(contains("Lago Abad"));
}

#[test]
fn the_variable_still_wins() {
    let place = Place::new(LAGO);
    place.settings("repo_git_identity = true\n");
    place.metadata().env("METADATA_AUTHOR", "Vera").arg("-c").arg(place.file()).assert().success();
    assert!(fs::read_to_string(place.file()).expect("readable").contains("Authors: \tVera\n"));
}

#[test]
fn only_on_or_off_is_accepted() {
    let place = Place::new(LAGO);
    place
        .metadata()
        .args(["--repo-git-identity", "yes"])
        .assert()
        .code(2)
        .stderr(contains("takes on or off, not 'yes'"));
    place.metadata().arg("--repo-git-identity").assert().code(2).stderr(contains("takes on or off"));
    place.metadata().arg("--unknown").assert().code(2).stderr(contains("unknown flag '--unknown'"));
}

#[test]
fn a_broken_setting_is_reported() {
    let place = Place::new(LAGO);
    place.settings("repo_git_identity = yes\n");
    place
        .metadata()
        .arg("-c")
        .arg(place.file())
        .assert()
        .code(1)
        .stderr(contains("repo_git_identity = true (or false)"));
}

#[test]
fn an_unreadable_repository_config_is_reported() {
    let place = Place::new(LAGO);
    place.settings("repo_git_identity = true\n");
    fs::write(place.repo().join(".git").join("config"), b"[user]\nname = \xff\n").expect("written");
    place
        .metadata()
        .arg("-c")
        .arg(place.file())
        .assert()
        .code(1)
        .stderr(contains("cannot read the repository's git config"));
}

#[test]
fn turning_it_off_goes_back_to_the_saved_author() {
    let place = Place::new(LAGO);
    place.settings("author = \"Alba\"\nrepo_git_identity = true\n");
    place.metadata().args(["--repo-git-identity", "off"]).assert().success().stdout(contains("the saved author"));
    assert_eq!(place.created_author(&place.file()), "Alba");
}
