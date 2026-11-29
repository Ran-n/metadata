/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/28 21:50:11.083275
+ Revised: 	2026/11/29 20:09:37.725833
*/

//! The TOML subset the settings file is written in: one `key = value` per line, basic strings with `\"` and `\\`
//! escapes, and `#` comments.

/// `text` with the line of `key` set to `key = value`: replaced where it is, else added at the end.
pub(super) fn with_line(text: &str, key: &str, value: &str) -> String {
    let line = format!("{key} = {value}");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    match key_line(text, key) {
        Some((index, _)) => lines[index] = line,
        None if lines.is_empty() => lines.extend([super::TEMPLATE.lines().next().unwrap_or_default().to_owned(), line]),
        None => lines.push(line),
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// `text` without its first `key = …` line; unchanged when there is none.
pub(super) fn without_line(text: &str, key: &str) -> String {
    let Some((index, _)) = key_line(text, key) else { return text.to_owned() };
    text.lines().enumerate().filter(|(at, _)| *at != index).map(|(_, line)| format!("{line}\n")).collect()
}

/// The index of the first `key = …` line and what follows its `=`.
pub(super) fn key_line<'a>(text: &'a str, key: &str) -> Option<(usize, &'a str)> {
    text.lines().enumerate().find_map(|(index, line)| {
        let rest = line.trim().strip_prefix(key)?.trim_start();
        rest.strip_prefix('=').map(|value| (index, value.trim()))
    })
}

/// A bare value without its `# comment`.
pub(super) fn without_comment(value: &str) -> &str {
    value.split_once('#').map_or(value, |(value, _)| value).trim()
}

/// A TOML basic string (`"…"` with `\"` and `\\` escapes), optionally followed by a `#` comment.
pub(super) fn parse_string(value: &str) -> Option<String> {
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => out.push(chars.next().filter(|escaped| matches!(escaped, '"' | '\\'))?),
            other => out.push(other),
        }
    }
    let rest = chars.as_str().trim();
    (rest.is_empty() || rest.starts_with('#')).then_some(out)
}

pub(super) fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
