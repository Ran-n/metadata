// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 18:57:35.525997
//+ Revised: 	2026/11/28 18:57:35.525997
// -----------------------------------------------------------------------------

//! `platform::ask_with`: the question goes out whole, the answer comes back without its line break.

use std::io::Cursor;

use metadata::platform::ask_with;

#[test]
fn the_question_is_written_and_the_answer_read_without_its_break() {
    for (input, expected) in [("Alba <a@example.com>\r\n", "Alba <a@example.com>"), ("Lago\n", "Lago"), ("Ana", "Ana")]
    {
        let mut output = Vec::new();
        let answer = ask_with("Author: ", &mut output, &mut Cursor::new(input)).expect("asked");
        assert_eq!(answer.as_deref(), Some(expected));
        assert_eq!(output, b"Author: ");
    }
}

#[test]
fn the_end_of_input_is_no_answer() {
    let answer = ask_with("Author: ", &mut Vec::new(), &mut Cursor::new("")).expect("asked");
    assert_eq!(answer, None);
}

#[test]
fn an_empty_line_is_an_empty_answer() {
    let answer = ask_with("Author: ", &mut Vec::new(), &mut Cursor::new("\n")).expect("asked");
    assert_eq!(answer.as_deref(), Some(""));
}
