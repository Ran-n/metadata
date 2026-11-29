/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 08:21:17.221857
+ Revised: 	2026/11/29 20:09:51.618939
*/

//! Checks the dependency direction between the layers, which are modules of one crate and so not enforced by
//! the build: `model` uses only itself, `platform` uses no other layer, `cli` never uses `app`, and `tools` (programs
//! beside `metadata`) use only `model` and `platform`, and nothing uses them.

use std::fs;
use std::path::Path;

/// Every `.rs` file of a layer: `src/<layer>.rs` and everything under `src/<layer>/`.
fn layer_sources(layer: &str) -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![src.join(format!("{layer}.rs"))];
    collect_rs(&src.join(layer), &mut files);
    files
        .into_iter()
        .filter(|path| path.is_file())
        .map(|path| {
            let text = fs::read_to_string(&path).expect("source file is readable");
            (path.display().to_string(), text)
        })
        .collect()
}

fn collect_rs(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for path in entries.map(|entry| entry.expect("directory entry is readable").path()) {
        if path.is_dir() {
            collect_rs(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

/// Fails if any file of `layer` mentions one of `forbidden`.
fn assert_layer_avoids(layer: &str, forbidden: &[&str]) {
    for (path, text) in layer_sources(layer) {
        for needle in forbidden {
            assert!(!text.contains(needle), "{path} uses `{needle}`, which the {layer} layer must not");
        }
    }
}

#[test]
fn model_uses_no_other_layer_and_no_operating_system() {
    let forbidden = ["crate::app", "crate::cli", "crate::platform", "std::fs", "std::time", "std::env", "std::io"];
    assert_layer_avoids("model", &forbidden);
}

#[test]
fn platform_uses_no_other_layer() {
    assert_layer_avoids("platform", &["crate::app", "crate::cli", "crate::model"]);
}

#[test]
fn cli_never_uses_the_composition_root() {
    assert_layer_avoids("cli", &["crate::app"]);
}

#[test]
fn tools_use_only_the_model_and_the_platform_and_nothing_uses_them() {
    assert_layer_avoids("tools", &["crate::app", "crate::cli"]);
    for layer in ["app", "cli", "model", "platform"] {
        assert_layer_avoids(layer, &["crate::tools"]);
    }
}

#[test]
fn every_layer_has_its_source() {
    for layer in ["app", "cli", "model", "platform", "tools"] {
        assert!(!layer_sources(layer).is_empty(), "src/{layer}.rs is missing");
    }
}
