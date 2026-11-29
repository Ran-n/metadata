/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.369741
+ Revised: 	2026/11/29 20:09:50.425611
*/

//! The release parsers on real answers from each forge, saved with `curl -L` from the v0.1.0 release (GitLab's
//! `permalink/latest` answers with a redirect, which is followed), and the offer rule over any two versions.

use std::fs;
use std::path::Path;

use metadata::model::update::check::{self, Answer, Status, is_offered};
use metadata::model::update::release::{Release, parse_github, parse_gitlab};
use proptest::prelude::*;
use semver::{Prerelease, Version};

fn golden(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(name)).expect("golden")
}

fn check_v010(release: &Release) {
    assert_eq!(release.version, Version::new(0, 1, 0));
    assert_eq!(release.assets.len(), 6);
    let binary = release.asset("metadata-0.1.0-linux-x86_64-portable").expect("the Linux program");
    assert!(binary.url.starts_with("https://"), "{}", binary.url);
    assert!(release.asset("metadata-0.1.0-windows-x86_64-portable.exe.b3").is_some());
}

#[test]
fn githubs_answer_reads() {
    let release = parse_github(&golden("github-release.json")).expect("a release");
    check_v010(&release);
    assert_eq!(release.page, "https://github.com/Ran-n/metadata/releases/tag/v0.1.0");
}

#[test]
fn gitlabs_answer_reads() {
    let release = parse_gitlab(&golden("gitlab-release.json")).expect("a release");
    check_v010(&release);
    assert!(release.page.contains("gitlab.com") && release.page.ends_with("v0.1.0"), "{}", release.page);
}

#[test]
fn the_first_release_had_no_signatures_so_it_offers_nothing() {
    let answers = vec![Answer {
        source: "GitHub",
        result: parse_github(&golden("github-release.json")).map_err(|e| e.to_string()),
    }];
    let status = check::decide(&Version::new(0, 0, 1), "linux-x86_64", None, answers);
    assert_eq!(status, Status::NoBuild(Version::new(0, 1, 0)));
}

fn version() -> impl Strategy<Value = Version> {
    (0_u64..4, 0_u64..4, 0_u64..4, prop::option::of(0_u64..3)).prop_map(|(major, minor, patch, pre)| {
        let mut version = Version::new(major, minor, patch);
        if let Some(number) = pre {
            version.pre = Prerelease::new(&format!("rc.{number}")).expect("a pre-release");
        }
        version
    })
}

proptest! {
    #[test]
    fn an_offer_is_always_newer_and_a_pre_release_only_reaches_a_pre_release(running in version(), candidate in version()) {
        let offered = is_offered(&running, &candidate);
        if offered {
            prop_assert!(candidate > running);
            prop_assert!(candidate.pre.is_empty() || !running.pre.is_empty());
        } else {
            prop_assert!(candidate <= running || (!candidate.pre.is_empty() && running.pre.is_empty()));
        }
    }
}
