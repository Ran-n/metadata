// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 19:25:50.455157
//+ Revised: 	2026/11/28 19:25:50.455157
// -----------------------------------------------------------------------------

//! Reading a repository's `[user]` name and email from its `.git/config` text, by git's rules.

use metadata::model::gitconfig::{Identity, identity};

#[test]
fn the_user_section_gives_name_and_email() {
    let text = "[core]\n\tname = not me\n[user]\n\tname = Lago Abad\n\temail = lago@example.com\n";
    let found = identity(text);
    assert_eq!(found.author().as_deref(), Some("Lago Abad <lago@example.com>"));
}

#[test]
fn sections_and_keys_ignore_case_and_the_last_value_wins() {
    let text = "[User]\nName = First\n[user]\nNAME = Second\n";
    assert_eq!(identity(text).author().as_deref(), Some("Second"));
}

#[test]
fn quotes_comments_and_escapes_follow_git() {
    let text = "[user]\n  name = \"Lago ; Abad\" ; a comment\n  email = l@example.com # another\n";
    assert_eq!(identity(text).author().as_deref(), Some("Lago ; Abad <l@example.com>"));
    let escaped = identity("[user]\nname = A\\\"B\\\\C\\tD\\\n");
    assert_eq!(escaped.name.as_deref(), Some("A\"B\\C\tD"));
    assert_eq!(identity("[user]\nname = new\\nline\n").name.as_deref(), Some("new\nline"));
}

#[test]
fn a_subsection_or_another_section_is_not_the_user() {
    let text = "[user \"work\"]\nname = Work\n[includeIf \"gitdir:x\"]\nname = X\n[user]\nemail = e@example.com\n";
    let found = identity(text);
    assert_eq!(found, Identity { name: None, email: Some("e@example.com".into()) });
    assert_eq!(found.author(), None, "an email without a name names nobody");
}

#[test]
fn a_name_without_email_is_used_alone_and_blanks_are_unset() {
    assert_eq!(identity("[user]\nname = Ana\nemail =  \n").author().as_deref(), Some("Ana"));
    assert_eq!(identity("[user]\nname = \"\"\n").author(), None);
    assert_eq!(identity("").author(), None);
}

#[test]
fn other_user_keys_are_ignored() {
    let found = identity("[user]\n\tsigningkey = ABC\n\tname = Ana\n\tuseConfigOnly = true\n");
    assert_eq!(found.author().as_deref(), Some("Ana"));
}
