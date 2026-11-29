// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/27 10:22:23.346826
//+ Revised: 	2026/11/29 00:04:34.642542
// -----------------------------------------------------------------------------

//! Who a new header names: `METADATA_AUTHOR`, else the repository's git identity (when the settings turn that on
//! and the repository has one), else the settings file's `author`.

/// Where the author came from, for `metadata --author`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Variable,
    Repository,
    Settings,
}

/// The places an author can come from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sources {
    /// `METADATA_AUTHOR`, written as is (`Name <email>` by convention).
    pub variable: Option<String>,
    /// The repository's own `user.name` and `user.email`, when the settings ask for it.
    pub repository: Option<String>,
    /// The settings file's `author`.
    pub settings: Option<String>,
}

/// The author and where it came from, or `None` when no source names anyone. Blank values count as unset.
pub fn resolve(sources: &Sources) -> Option<(String, Origin)> {
    [
        (&sources.variable, Origin::Variable),
        (&sources.repository, Origin::Repository),
        (&sources.settings, Origin::Settings),
    ]
    .into_iter()
    .find_map(|(value, origin)| given(value.as_deref()).map(|author| (author, origin)))
}

/// The trimmed value, or `None` when it is unset or blank.
pub fn given(value: Option<&str>) -> Option<String> {
    value.map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned)
}

/// An author's name and e-mail: `Name <email>` gives both, anything else is all name.
pub fn split(author: &str) -> (&str, Option<&str>) {
    let author = author.trim();
    match author.strip_suffix('>').and_then(|rest| rest.rsplit_once('<')) {
        Some((name, email)) if !email.trim().is_empty() => (name.trim(), Some(email.trim())),
        Some((name, _)) => (name.trim(), None),
        None => (author, None),
    }
}

/// `Name <email>`, or the name alone when the e-mail is blank.
pub fn joined(name: &str, email: &str) -> String {
    let (name, email) = (name.trim(), email.trim());
    if email.is_empty() { name.to_owned() } else { format!("{name} <{email}>") }
}
