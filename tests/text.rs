// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 23:43:15.561291
//+ Revised: 	2026/11/26 23:43:15.561291
// -----------------------------------------------------------------------------

//! `Text`: a file's lines keep their own breaks, BOM and final newline through every edit.

use metadata::model::text::Text;

fn strings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn render_gives_back_what_was_parsed() {
    for content in ["", "a", "a\n", "a\r\nb\r\n", "a\nb\r\nc", "\u{feff}a\n", "a\rb\n", "\n\n"] {
        assert_eq!(Text::parse(content).render(), content, "{content:?}");
    }
}

#[test]
fn lines_have_no_breaks_and_a_lone_cr_stays_text() {
    let text = Text::parse("a\r\nb\rc\nd");
    assert_eq!(text.lines().collect::<Vec<_>>(), ["a", "b\rc", "d"]);
    assert_eq!(text.len(), 3);
    assert_eq!(text.line(2), Some("d"));
    assert_eq!(text.line(3), None);
}

#[test]
fn an_empty_file_has_no_lines() {
    let text = Text::parse("");
    assert!(text.is_empty());
    assert_eq!(text.len(), 0);
}

#[test]
fn new_lines_use_the_files_first_break() {
    let mut text = Text::parse("a\r\nb\n");
    text.insert(0, strings(&["x"]));
    assert_eq!(text.render(), "x\r\na\r\nb\n");
}

#[test]
fn a_file_without_breaks_gets_lf() {
    let mut text = Text::parse("a");
    text.insert(0, strings(&["x"]));
    assert_eq!(text.render(), "x\na");
}

#[test]
fn the_bom_stays_in_front() {
    let mut text = Text::parse("\u{feff}a\n");
    text.insert(0, strings(&["x"]));
    assert_eq!(text.render(), "\u{feff}x\na\n");
    assert_eq!(text.line(0), Some("x"));
}

#[test]
fn inserting_after_an_unterminated_last_line_keeps_the_file_unterminated() {
    let mut text = Text::parse("a");
    text.insert(1, strings(&["x", "y"]));
    assert_eq!(text.render(), "a\nx\ny");
}

#[test]
fn inserting_at_the_end_of_a_terminated_file_keeps_its_newline() {
    let mut text = Text::parse("a\n");
    text.insert(1, strings(&["x"]));
    assert_eq!(text.render(), "a\nx\n");
}

#[test]
fn inserting_into_an_empty_file_ends_every_line() {
    let mut text = Text::parse("");
    text.insert(0, strings(&["x", ""]));
    assert_eq!(text.render(), "x\n\n");
}

#[test]
fn removing_the_end_of_an_unterminated_file_is_the_inverse_of_inserting() {
    let mut text = Text::parse("a");
    text.insert(1, strings(&["x", "y"]));
    text.remove(1..3);
    assert_eq!(text.render(), "a");
}

#[test]
fn removing_inside_keeps_the_other_breaks() {
    let mut text = Text::parse("a\r\nb\r\nc");
    text.remove(1..2);
    assert_eq!(text.render(), "a\r\nc");
}

#[test]
fn removing_nothing_at_the_end_changes_nothing() {
    let mut text = Text::parse("a\nb");
    text.remove(2..2);
    assert_eq!(text.render(), "a\nb");
}

#[test]
fn set_keeps_the_lines_break() {
    let mut text = Text::parse("a\r\nb");
    text.set(0, "x".into());
    text.set(1, "y".into());
    assert_eq!(text.render(), "x\r\ny");
}

#[test]
fn replace_gives_the_last_new_line_the_old_break() {
    let mut text = Text::parse("a\r\nb");
    text.replace(1, strings(&["x", "y"]));
    assert_eq!(text.render(), "a\r\nx\r\ny");
    text.replace(0, Vec::new());
    assert_eq!(text.render(), "x\r\ny");
}
