// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/28 19:25:50.390481
//+ Revised: 	2026/11/29 00:04:34.671757
// -----------------------------------------------------------------------------

//! A repository's git identity, read from the text of its `.git/config`: the `name` and `email` of `[user]`.
//!
//! Git's own rules as far as they matter here: section and key names ignore case, the last value wins, values may be
//! quoted, `#` and `;` start a comment outside quotes, and `\"`, `\\`, `\t` and `\n` are escapes. `[include]`
//! files are not followed.

/// The `[user]` values found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

impl Identity {
    /// `Name <email>`, or the name alone; `None` without a name.
    pub fn author(&self) -> Option<String> {
        let name = self.name.as_deref().map(str::trim).filter(|name| !name.is_empty())?;
        Some(super::author::joined(name, self.email.as_deref().unwrap_or_default()))
    }
}

/// The `[user]` name and email in `text`.
pub fn identity(text: &str) -> Identity {
    let mut identity = Identity::default();
    let mut in_user = false;
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            in_user = header.split(']').next().is_some_and(|name| name.trim().eq_ignore_ascii_case("user"));
        } else if in_user && let Some((key, value)) = line.split_once('=') {
            let slot = match key.trim().to_ascii_lowercase().as_str() {
                "name" => &mut identity.name,
                "email" => &mut identity.email,
                _ => continue,
            };
            *slot = Some(value_of(value));
        }
    }
    identity
}

/// A value without its comment and quotes, with its escapes resolved.
fn value_of(raw: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut chars = raw.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '#' | ';' if !quoted => break,
            '\\' => out.push(match chars.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                Some(other) => other,
                None => break,
            }),
            other => out.push(other),
        }
    }
    out.trim().to_owned()
}
