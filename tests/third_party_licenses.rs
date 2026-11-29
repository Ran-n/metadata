/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:29.078882
+ Revised: 	2026/11/29 20:44:53.315854
*/

//! `docs/third-party-licenses.md`, which the About section points to, lists every crate the program is built from,
//! each with its version and license, exactly as `cargo tree` reads them from `Cargo.lock`. After a dependency
//! change, `METADATA_BLESS=1 cargo test --test third_party_licenses` rewrites the list (the file's header stays).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Where the generated list starts; everything above it is the file's own header.
const TITLE: &str = "# Third-party licenses\n";

/// The crates the program is built from, as `| name | version | license |` rows sorted by name and version.
fn crate_rows() -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let out = Command::new(cargo)
        .args(["tree", "--locked", "--color", "never", "-e", "normal", "--target", "all", "--prefix", "none"])
        .args(["--format", "{p}|{l}"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree runs");
    assert!(out.status.success(), "cargo tree: {}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).expect("text");
    let rows: BTreeSet<(String, String, String)> = text.lines().filter_map(row).collect();
    rows.into_iter().map(|(name, version, license)| format!("| {name} | {version} | {license} |")).collect()
}

/// One `cargo tree` line as (name, version, license), or `None` for this crate itself.
fn row(line: &str) -> Option<(String, String, String)> {
    let (package, license) = line.split_once('|')?;
    let mut words = package.split_whitespace();
    let (name, version) = (words.next()?, words.next()?.trim_start_matches('v'));
    if name == env!("CARGO_PKG_NAME") {
        return None;
    }
    let license = license.trim_end_matches(" (*)").replace('/', " OR ");
    Some((name.to_owned(), version.to_owned(), license))
}

fn expected_list() -> String {
    let rows = crate_rows();
    format!(
        "{TITLE}\n[README](../README.md) · [Design decisions](design-decisions.md) · [Releases](releases.md) · **Third-party \
         licenses**\n\nmetadata is under the PayBack License (PBL) v2.0 (see [LICENSE](../LICENSE)). It is built from \
         these {} open-source crates, each under its own license, read from `Cargo.lock` by `cargo tree`. Where a \
         license reads `A OR B`, the crate may be used under either.\n\n| Crate | Version | License |\n|---|---|---|\n{}\n",
        rows.len(),
        rows.join("\n")
    )
}

#[test]
fn the_third_party_license_list_matches_the_lock_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs").join("third-party-licenses.md");
    let file = fs::read_to_string(&path).unwrap_or_default();
    let header = file.find(TITLE).map_or("", |start| &file[..start]);
    let expected = format!("{header}{}", expected_list());
    if std::env::var_os("METADATA_BLESS").is_some() {
        fs::write(&path, &expected).expect("written");
        return;
    }
    let differs = file.lines().zip(expected.lines()).find(|(have, want)| have != want);
    assert!(
        file == expected,
        "docs/third-party-licenses.md is stale (first difference {differs:?}, {} lines against {}): run \
         METADATA_BLESS=1 cargo test --test third_party_licenses",
        file.lines().count(),
        expected.lines().count()
    );
}

#[test]
fn a_tree_line_reads_as_name_version_and_license() {
    let ring = ("ring".to_owned(), "0.17.14".to_owned(), "Apache-2.0 AND ISC".to_owned());
    assert_eq!(row("ring v0.17.14|Apache-2.0 AND ISC (*)"), Some(ring));
    let derive = row("serde_derive v1.0.229 (proc-macro)|MIT/Apache-2.0").expect("a crate");
    assert_eq!(derive.2, "MIT OR Apache-2.0");
    assert_eq!(row(r"metadata v0.1.0 (D:\sw\metadata)|"), None);
}
