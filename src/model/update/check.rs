/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:15.908687
+ Revised: 	2026/11/29 20:09:38.424724
*/

//! What the forges' answers mean for this copy: the newest release any of them reports, and whether it is an update
//! this copy can install.

use semver::Version;

use super::release::{Asset, Release};
use super::target::{asset_name, checksum_name, signature_name};

/// One forge's answer: its name and the release it reports, or why it couldn't say.
#[derive(Debug, Clone)]
pub struct Answer {
    pub source: &'static str,
    pub result: Result<Release, String>,
}

/// An update this copy can install: the release and its three files for this system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub release: Release,
    pub binary: Asset,
    pub checksum: Asset,
    pub signature: Asset,
}

/// Where this copy stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Built from source: it never checks or replaces itself.
    SourceBuild,
    UpToDate,
    Available(Offer),
    /// A newer release exists, but its program, checksum or signature for this system is missing.
    NoBuild(Version),
    /// A newer release exists, but the user skipped it (or a newer one).
    Skipped(Version),
    /// Every forge failed; each one's reason, in order.
    Failed(Vec<String>),
}

/// Decides from `answers` (in the forges' order) what copy `running` for `target` should do. The newest version any
/// forge reports counts, and on a tie the earlier forge's files are used. A pre-release is offered only to a copy that
/// is a pre-release itself.
pub fn decide(running: &Version, target: &str, skipped: Option<&Version>, answers: Vec<Answer>) -> Status {
    let mut reasons = Vec::new();
    let mut newest: Option<Release> = None;
    for answer in answers {
        match answer.result {
            Ok(release) if newest.as_ref().is_none_or(|best| release.version > best.version) => newest = Some(release),
            Ok(_) => {}
            Err(reason) => reasons.push(format!("{}: {reason}", answer.source)),
        }
    }
    let Some(release) = newest else { return Status::Failed(reasons) };
    if !is_offered(running, &release.version) {
        return Status::UpToDate;
    }
    if skipped.is_some_and(|skipped| *skipped >= release.version) {
        return Status::Skipped(release.version);
    }
    offer(release, target)
}

/// Whether `candidate` is an update for `running`: newer, and a full release unless `running` is a pre-release.
pub fn is_offered(running: &Version, candidate: &Version) -> bool {
    candidate > running && (candidate.pre.is_empty() || !running.pre.is_empty())
}

/// The offer for `release` when it has all three files for `target`.
fn offer(release: Release, target: &str) -> Status {
    let binary_name = asset_name(&release.version.to_string(), target);
    let find = |name: &str| release.asset(name).cloned();
    let files = (find(&binary_name), find(&checksum_name(&binary_name)), find(&signature_name(&binary_name)));
    match files {
        (Some(binary), Some(checksum), Some(signature)) => {
            Status::Available(Offer { release, binary, checksum, signature })
        }
        _ => Status::NoBuild(release.version),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: &str = "linux-x86_64";

    fn release(version: &str, names: &[&str]) -> Release {
        let assets = names.iter().map(|name| Asset { name: (*name).to_owned(), url: format!("u/{name}") }).collect();
        Release { version: Version::parse(version).expect("a version"), page: format!("p/{version}"), assets }
    }

    fn complete(version: &str) -> Release {
        let binary = asset_name(version, TARGET);
        release(version, &[&binary, &checksum_name(&binary), &signature_name(&binary)])
    }

    fn ok(source: &'static str, release: Release) -> Answer {
        Answer { source, result: Ok(release) }
    }

    fn failed(source: &'static str, reason: &str) -> Answer {
        Answer { source, result: Err(reason.to_owned()) }
    }

    fn decide_for(running: &str, answers: Vec<Answer>) -> Status {
        decide(&Version::parse(running).expect("a version"), TARGET, None, answers)
    }

    #[test]
    fn a_newer_complete_release_is_offered_with_its_three_files() {
        let Status::Available(offer) = decide_for("1.0.0", vec![ok("GitHub", complete("1.1.0"))]) else {
            panic!("an offer")
        };
        assert_eq!(offer.binary.name, "metadata-1.1.0-linux-x86_64-portable");
        assert_eq!(offer.checksum.name, "metadata-1.1.0-linux-x86_64-portable.b3");
        assert_eq!(offer.signature.name, "metadata-1.1.0-linux-x86_64-portable.minisig");
    }

    #[test]
    fn the_same_or_an_older_version_is_up_to_date() {
        for version in ["1.0.0", "0.9.9"] {
            assert_eq!(decide_for("1.0.0", vec![ok("GitHub", complete(version))]), Status::UpToDate, "{version}");
        }
    }

    #[test]
    fn a_release_missing_any_of_its_files_has_no_build() {
        let binary = asset_name("1.1.0", TARGET);
        let sets = [
            vec![checksum_name(&binary), signature_name(&binary)],
            vec![binary.clone(), signature_name(&binary)],
            vec![binary.clone(), checksum_name(&binary)],
            vec![binary.clone(), checksum_name(&binary), format!("{binary}.sig")],
        ];
        for names in sets {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let status = decide_for("1.0.0", vec![ok("GitHub", release("1.1.0", &names))]);
            assert_eq!(status, Status::NoBuild(Version::new(1, 1, 0)), "{names:?}");
        }
    }

    #[test]
    fn a_skipped_version_stays_quiet_until_a_newer_one() {
        let running = Version::new(1, 0, 0);
        let skip = Version::new(1, 1, 0);
        let status = decide(&running, TARGET, Some(&skip), vec![ok("GitHub", complete("1.1.0"))]);
        assert_eq!(status, Status::Skipped(Version::new(1, 1, 0)));
        let status = decide(&running, TARGET, Some(&skip), vec![ok("GitHub", complete("1.2.0"))]);
        assert!(matches!(status, Status::Available(_)), "{status:?}");
    }

    #[test]
    fn pre_releases_reach_only_pre_releases() {
        assert_eq!(decide_for("1.0.0", vec![ok("GitHub", complete("1.1.0-rc.1"))]), Status::UpToDate);
        assert!(matches!(decide_for("1.1.0-beta.1", vec![ok("GitHub", complete("1.1.0-rc.1"))]), Status::Available(_)));
    }

    #[test]
    fn one_forge_down_either_way_still_decides() {
        let first_down = vec![failed("GitHub", "timed out"), ok("GitLab", complete("1.1.0"))];
        assert!(matches!(decide_for("1.0.0", first_down), Status::Available(_)));
        let second_down = vec![ok("GitHub", complete("1.1.0")), failed("GitLab", "timed out")];
        assert!(matches!(decide_for("1.0.0", second_down), Status::Available(_)));
    }

    #[test]
    fn the_newest_wins_and_a_tie_keeps_the_first_forges_files() {
        let newest_second = vec![ok("GitHub", complete("1.1.0")), ok("GitLab", complete("1.2.0"))];
        let Status::Available(offer) = decide_for("1.0.0", newest_second) else { panic!("an offer") };
        assert_eq!(offer.release.version, Version::new(1, 2, 0));
        let mut second = complete("1.1.0");
        second.page = "gitlab page".to_owned();
        let tie = vec![ok("GitHub", complete("1.1.0")), ok("GitLab", second)];
        let Status::Available(offer) = decide_for("1.0.0", tie) else { panic!("an offer") };
        assert_eq!(offer.release.page, "p/1.1.0");
    }

    #[test]
    fn every_forge_down_reports_each_reason_in_order() {
        let status = decide_for("1.0.0", vec![failed("GitHub", "the server answered 429"), failed("GitLab", "x")]);
        assert_eq!(status, Status::Failed(vec!["GitHub: the server answered 429".into(), "GitLab: x".into()]));
    }
}
