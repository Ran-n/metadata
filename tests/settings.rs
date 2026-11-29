// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 18:50:41.008527
//+ Revised: 	2026/11/28 21:50:11.460238
// -----------------------------------------------------------------------------

//! The settings file: reading and writing its `author` and `config_editor` lines, saving changes from the screen, and
//! where the file lives on each system.

use std::path::{Path, PathBuf};

use metadata::model::config::{self, ConfigEditor, Settings, Switch};
use metadata::platform::{Family, config_path};

// ---- the settings text ----

#[test]
fn author_reads_a_quoted_value_with_escapes_and_a_comment() {
    let text = "# settings\nother = 1\n  author = \"Lago \\\"L\\\" \\\\ Abad <l@example.com>\"  # me\n";
    assert_eq!(config::author(text), Ok(Some("Lago \"L\" \\ Abad <l@example.com>".into())));
}

#[test]
fn no_author_line_means_none() {
    assert_eq!(config::author(""), Ok(None));
    assert_eq!(config::author("# only a comment\nauthors_extra = \"x\"\n"), Ok(None));
}

#[test]
fn a_malformed_author_line_is_an_error_with_its_number() {
    for text in ["\nauthor = Lago\n", "\nauthor = \"open\n", "\nauthor = \"a\" b\n", "\nauthor = \"bad \\n\"\n"] {
        let bad = config::author(text).expect_err(text);
        assert_eq!(bad.line, 2, "{text:?}");
        assert_eq!(bad.to_string(), "line 2 should read author = \"Name <email>\"");
    }
}

#[test]
fn with_author_starts_a_new_file_with_a_comment() {
    let text = config::with_author("", "Alba <a@example.com>");
    assert!(text.starts_with("# metadata settings"), "{text}");
    assert!(text.ends_with("\nauthor = \"Alba <a@example.com>\"\n"), "{text}");
}

#[test]
fn with_author_replaces_the_line_and_keeps_the_others() {
    let text = config::with_author("# mine\nauthor = \"Old\"\nother = 1\n", "New \"N\"");
    assert_eq!(text, "# mine\nauthor = \"New \\\"N\\\"\"\nother = 1\n");
    assert_eq!(config::author(&text), Ok(Some("New \"N\"".into())));
}

#[test]
fn with_author_appends_when_there_is_no_author_line() {
    assert_eq!(config::with_author("other = 1", "A"), "other = 1\nauthor = \"A\"\n");
}

// ---- where the settings file is ----

fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |key| pairs.iter().find(|(name, _)| *name == key).map(|(_, value)| (*value).to_owned())
}

#[test]
fn metadata_config_names_the_file_on_every_system() {
    for family in [Family::Windows, Family::Unix] {
        let path = config_path(vars(&[("METADATA_CONFIG", "x.toml"), ("APPDATA", "a"), ("HOME", "h")]), family);
        assert_eq!(path, Some(PathBuf::from("x.toml")));
    }
}

#[test]
fn windows_uses_appdata() {
    let path = config_path(vars(&[("APPDATA", "C:\\Roaming"), ("HOME", "h")]), Family::Windows);
    assert_eq!(path, Some(Path::new("C:\\Roaming").join("metadata").join("config.toml")));
    assert_eq!(config_path(vars(&[("HOME", "h")]), Family::Windows), None);
}

#[test]
fn unix_uses_xdg_config_home_then_home() {
    let xdg = config_path(vars(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/h")]), Family::Unix);
    assert_eq!(xdg, Some(Path::new("/x").join("metadata").join("config.toml")));
    let home = config_path(vars(&[("HOME", "/h"), ("XDG_CONFIG_HOME", " ")]), Family::Unix);
    assert_eq!(home, Some(Path::new("/h").join(".config").join("metadata").join("config.toml")));
    assert_eq!(config_path(vars(&[]), Family::Unix), None);
}

// ---- config_editor and saving from the screen ----

#[test]
fn config_editor_is_tui_unless_set_to_text() {
    assert_eq!(config::config_editor(""), Ok(ConfigEditor::Tui));
    assert_eq!(config::config_editor("config_editor = \"text\" # mine\n"), Ok(ConfigEditor::Text));
    assert_eq!(config::config_editor("config_editor = \"tui\"\n"), Ok(ConfigEditor::Tui));
    for bad in ["config_editor = \"vim\"\n", "config_editor = text\n"] {
        let error = config::config_editor(bad).expect_err("not tui or text");
        assert_eq!(error.to_string(), "line 1 should read config_editor = \"tui\" (or \"text\")", "{bad}");
    }
    assert!(config::parse("config_editor = 1\n").is_err(), "a bad config_editor makes the settings unreadable");
}

#[test]
fn with_changes_rewrites_only_what_changed() {
    let text = "# mine\nauthor = \"A\" # me\nrepo_git_identity = false\n";
    let old = config::parse(text).expect("readable");
    assert_eq!(config::with_changes(text, &old, &old), text, "nothing changed, nothing rewritten");
    let new = Settings { repo_git_identity: Switch::On, config_editor: ConfigEditor::Text, ..old.clone() };
    let changed = config::with_changes(text, &old, &new);
    assert_eq!(changed, "# mine\nauthor = \"A\" # me\nrepo_git_identity = true\nconfig_editor = \"text\"\n");
    let cleared = Settings { author: None, ..old.clone() };
    assert_eq!(config::with_changes(text, &old, &cleared), text, "a cleared author leaves its line");
}

#[test]
fn the_template_sets_nothing_and_ignores_nothing() {
    assert_eq!(config::parse(config::TEMPLATE), Ok(Settings::default()));
    assert!(config::ignored(config::TEMPLATE).is_empty());
}
