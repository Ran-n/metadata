/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:15.836419
+ Revised: 	2026/11/29 20:09:38.680537
*/

//! A release as a forge describes it, read from the JSON GitHub and GitLab answer for their latest release.

use std::fmt;

use semver::Version;
use serde_json::Value;

/// One file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    /// Where the file is downloaded from.
    pub url: String,
}

/// A published release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The release's web page, for a manual download.
    pub page: String,
    pub assets: Vec<Asset>,
}

impl Release {
    /// The attached file called `name`.
    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// Why a forge's answer couldn't be read as a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    NotJson,
    /// A field the answer must have is missing or isn't text; names its path.
    Missing(&'static str),
    /// The tag isn't a version, with or without a leading `v`.
    BadTag(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotJson => write!(f, "the answer wasn't JSON"),
            Self::Missing(field) => write!(f, "the answer has no {field}"),
            Self::BadTag(tag) => write!(f, "the tag {tag:?} isn't a version"),
        }
    }
}

/// The version a tag names: `v1.2.3` or `1.2.3`.
pub fn parse_tag(tag: &str) -> Result<Version, ParseError> {
    let bare = tag.strip_prefix('v').unwrap_or(tag);
    Version::parse(bare).map_err(|_| ParseError::BadTag(tag.to_owned()))
}

/// GitHub's `releases/latest` answer: `tag_name`, `html_url`, `assets[].name` and `browser_download_url`.
pub fn parse_github(json: &str) -> Result<Release, ParseError> {
    let root: Value = serde_json::from_str(json).map_err(|_| ParseError::NotJson)?;
    let list = root.get("assets").and_then(Value::as_array).ok_or(ParseError::Missing("assets"))?;
    let assets = list
        .iter()
        .map(|asset| {
            let name = text(asset, "name", "assets[].name")?;
            Ok(Asset { name, url: text(asset, "browser_download_url", "assets[].browser_download_url")? })
        })
        .collect::<Result<_, ParseError>>()?;
    let version = parse_tag(&text(&root, "tag_name", "tag_name")?)?;
    Ok(Release { version, page: text(&root, "html_url", "html_url")?, assets })
}

/// GitLab's `releases/permalink/latest` answer: `tag_name`, `_links.self`, `assets.links[].name` and
/// `direct_asset_url` (else `url`).
pub fn parse_gitlab(json: &str) -> Result<Release, ParseError> {
    let root: Value = serde_json::from_str(json).map_err(|_| ParseError::NotJson)?;
    let links = root.pointer("/assets/links").and_then(Value::as_array).ok_or(ParseError::Missing("assets.links"))?;
    let assets = links
        .iter()
        .map(|link| {
            let name = text(link, "name", "assets.links[].name")?;
            let url = text(link, "direct_asset_url", "").or_else(|_| text(link, "url", "assets.links[].url"))?;
            Ok(Asset { name, url })
        })
        .collect::<Result<_, ParseError>>()?;
    let version = parse_tag(&text(&root, "tag_name", "tag_name")?)?;
    let page = root.pointer("/_links/self").and_then(Value::as_str).ok_or(ParseError::Missing("_links.self"))?;
    Ok(Release { version, page: page.to_owned(), assets })
}

/// The text field `key` of `value`; `path` names it in the error.
fn text(value: &Value, key: &str, path: &'static str) -> Result<String, ParseError> {
    value.get(key).and_then(Value::as_str).map(str::to_owned).ok_or(ParseError::Missing(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_read_with_or_without_v() {
        assert_eq!(parse_tag("v1.2.3"), Ok(Version::new(1, 2, 3)));
        assert_eq!(parse_tag("1.2.3"), Ok(Version::new(1, 2, 3)));
        assert_eq!(parse_tag("v1.2.3-rc.1").map(|v| v.pre.to_string()), Ok("rc.1".to_owned()));
        for bad in ["", "v", "vv1.2.3", "1.2", "latest", "V1.2.3"] {
            assert_eq!(parse_tag(bad), Err(ParseError::BadTag(bad.to_owned())), "{bad}");
        }
    }

    #[test]
    fn a_github_answer_without_a_field_names_it() {
        let cases = [
            ("[]", ParseError::Missing("assets")),
            ("{", ParseError::NotJson),
            (r#"{"assets": [{"name": "a"}]}"#, ParseError::Missing("assets[].browser_download_url")),
            (r#"{"assets": [], "html_url": "p"}"#, ParseError::Missing("tag_name")),
            (r#"{"assets": [], "tag_name": "v1.0.0"}"#, ParseError::Missing("html_url")),
        ];
        for (json, error) in cases {
            assert_eq!(parse_github(json), Err(error), "{json}");
        }
    }

    #[test]
    fn a_gitlab_link_without_a_direct_url_uses_its_url() {
        let json = r#"{"tag_name": "v2.0.0", "_links": {"self": "page"},
            "assets": {"links": [{"name": "a", "url": "u"}, {"name": "b", "direct_asset_url": "d", "url": "u"}]}}"#;
        let release = parse_gitlab(json).expect("a release");
        assert_eq!(release.asset("a").map(|a| a.url.as_str()), Some("u"));
        assert_eq!(release.asset("b").map(|a| a.url.as_str()), Some("d"));
        assert_eq!(release.asset("c"), None);
        assert_eq!(release.page, "page");
    }

    #[test]
    fn a_gitlab_answer_without_a_field_names_it() {
        let cases = [
            (r#"{"tag_name": "v1.0.0"}"#, ParseError::Missing("assets.links")),
            (r#"{"assets": {"links": [{}]}}"#, ParseError::Missing("assets.links[].name")),
            (r#"{"assets": {"links": [{"name": "a"}]}}"#, ParseError::Missing("assets.links[].url")),
            (r#"{"assets": {"links": []}, "tag_name": "v1.0.0"}"#, ParseError::Missing("_links.self")),
            (r#"{"assets": {"links": []}, "tag_name": "x"}"#, ParseError::BadTag("x".to_owned())),
        ];
        for (json, error) in cases {
            assert_eq!(parse_gitlab(json), Err(error), "{json}");
        }
    }

    #[test]
    fn errors_read_as_sentences() {
        assert_eq!(ParseError::Missing("tag_name").to_string(), "the answer has no tag_name");
        assert_eq!(ParseError::NotJson.to_string(), "the answer wasn't JSON");
        assert_eq!(ParseError::BadTag("x".into()).to_string(), "the tag \"x\" isn't a version");
    }
}
