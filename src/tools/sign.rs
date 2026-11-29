/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.612739
+ Revised: 	2026/11/29 20:09:47.141349
*/

//! `metadata-sign`: makes a release key pair, signs release files and checks their signatures.
//!
//! ```text
//! metadata-sign keygen <secret-file>        new secret key in <secret-file> (never overwritten); prints its public key
//! metadata-sign public <secret-file>        the public key again, in hex and in minisign's form
//! metadata-sign sign <secret-file> <file>…  writes <file>.minisig beside each file
//! metadata-sign verify <file>…              checks each <file>.minisig against the built-in release keys
//! metadata-sign keys                        the built-in release keys in minisign's form, signing key first
//! metadata-sign asset-name <target> [setup] the release file name of this version for <target> (its installer)
//! ```
//!
//! `<secret-file>` may be `-`: the key is then pasted at a prompt that doesn't show it, or piped in. Files are signed
//! as this checkout's version, so a file whose name doesn't start with `metadata-<version>-` is refused.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::model::update::overrides;
use crate::model::update::signature::{self, PublicKey, SecretKey, hashes, minisign};
use crate::model::update::target::{self, APP, VERSION};
use crate::platform;

const USAGE: &str = "\
Usage: metadata-sign keygen <secret-file>
       metadata-sign public <secret-file>
       metadata-sign sign <secret-file> <file>...
       metadata-sign verify <file>...
       metadata-sign keys
       metadata-sign asset-name <target> [setup]

<secret-file> may be -: the key is then typed at a hidden prompt or piped in.
";

/// Exit code for a command line that can't be understood.
const USAGE_ERROR: u8 = 2;

/// Where a secret key comes from when `-` is given.
pub trait KeyInput {
    /// The key's text: typed at a hidden prompt in a terminal, else read from standard input.
    fn read_key(&mut self) -> io::Result<String>;
}

/// The real terminal and standard input.
pub struct Stdin;

impl KeyInput for Stdin {
    fn read_key(&mut self) -> io::Result<String> {
        platform::read_secret("Secret key (not shown): ")
    }
}

/// What a run may use: its output, a way to read a key, and the environment.
pub struct Tool<'a> {
    pub out: &'a mut dyn Write,
    pub input: &'a mut dyn KeyInput,
    pub var: &'a dyn Fn(&str) -> Option<String>,
}

/// Runs `metadata-sign` with `args` (without the program name); errors go to `err`.
pub fn run(args: &[String], tool: &mut Tool<'_>, err: &mut dyn Write) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["keygen", file] => keygen(tool, Path::new(file)),
        ["public", file] => {
            read_secret(tool, file).and_then(|secret| print_public(tool, &signature::public_of(&secret)))
        }
        ["sign", file, assets @ ..] if !assets.is_empty() => sign(tool, file, assets),
        ["verify", assets @ ..] if !assets.is_empty() => verify(tool, assets),
        ["keys"] => keys(tool),
        ["asset-name", target] => asset(tool, target, target::asset_name),
        ["asset-name", target, "setup"] => asset(tool, target, target::setup_name),
        _ => {
            let _ = write!(err, "{USAGE}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn keygen(tool: &mut Tool<'_>, file: &Path) -> Result<(), String> {
    let secret = platform::random_key().map_err(|error| format!("cannot make a random key: {error}"))?;
    platform::create_new(file, &format!("{}\n", signature::hex(&secret)))
        .map_err(|error| format!("cannot write {}: {error}", file.display()))?;
    print_public(tool, &signature::public_of(&secret))
}

fn print_public(tool: &mut Tool<'_>, key: &PublicKey) -> Result<(), String> {
    let text = format!("{}\n{}\n", signature::hex(key), signature::minisign_public(key));
    tool.out.write_all(text.as_bytes()).map_err(|error| error.to_string())
}

/// The secret key in `file`, or from [`KeyInput`] for `-`.
fn read_secret(tool: &mut Tool<'_>, file: &str) -> Result<SecretKey, String> {
    let text = if file == "-" {
        tool.input.read_key().map_err(|error| format!("cannot read the key: {error}"))?
    } else {
        let bytes = platform::read(Path::new(file)).map_err(|error| format!("cannot read {file}: {error}"))?;
        String::from_utf8(bytes).map_err(|_| format!("{file} is not a secret key"))?
    };
    signature::parse_secret(&text).map_err(|error| format!("{error}"))
}

/// Signs every asset, after checking every name, so nothing is signed when one name is wrong.
fn sign(tool: &mut Tool<'_>, file: &str, assets: &[&str]) -> Result<(), String> {
    let prefix = format!("{APP}-{VERSION}-");
    if let Some(wrong) = assets.iter().find(|asset| !file_name(asset).starts_with(&prefix)) {
        return Err(format!("{wrong} isn't a file of this version: release files start with {prefix}"));
    }
    let secret = read_secret(tool, file)?;
    for asset in assets {
        let hashes = hashes::of(&read(asset)?);
        let comment = minisign::statement(VERSION, &file_name(asset), &hashes.blake3);
        let text = minisign::write(&secret, &hashes.blake2b, &comment).map_err(|error| error.to_string())?;
        let target = signature_path(asset);
        platform::replace(&target, &text).map_err(|error| format!("cannot write {}: {error}", target.display()))?;
        writeln!(tool.out, "signed {asset}").map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Checks every asset's signature and reports each; fails if any doesn't hold.
fn verify(tool: &mut Tool<'_>, assets: &[&str]) -> Result<(), String> {
    let keys = trusted_keys(tool.var)?;
    let mut failed = 0;
    for asset in assets {
        let line = match verify_one(&keys, asset) {
            Ok(()) => format!("{asset}: good signature"),
            Err(why) => {
                failed += 1;
                format!("{asset}: {why}")
            }
        };
        writeln!(tool.out, "{line}").map_err(|error| error.to_string())?;
    }
    if failed == 0 { Ok(()) } else { Err(format!("{failed} of {} signatures don't hold", assets.len())) }
}

fn verify_one(keys: &[PublicKey], asset: &str) -> Result<(), String> {
    let bytes = read(asset)?;
    let signature_file = signature_path(asset);
    let text = platform::read(&signature_file)
        .map_err(|error| format!("cannot read {}: {error}", signature_file.display()))?;
    let parsed = minisign::parse(&String::from_utf8_lossy(&text)).map_err(|error| error.to_string())?;
    let hashes = hashes::of(&bytes);
    let expected = minisign::statement(VERSION, &file_name(asset), &hashes.blake3);
    let key = minisign::accept(&parsed, keys, &expected).map_err(|error| error.to_string())?;
    minisign::check_file(&parsed, &key, &hashes.blake2b).map_err(|error| error.to_string())
}

fn keys(tool: &mut Tool<'_>) -> Result<(), String> {
    let text: String =
        trusted_keys(tool.var)?.iter().map(|key| format!("{}\n", signature::minisign_public(key))).collect();
    tool.out.write_all(text.as_bytes()).map_err(|error| error.to_string())
}

/// The built-in release keys; a debug build trusts only `METADATA_UPDATE_KEY` when it is set.
fn trusted_keys(var: &dyn Fn(&str) -> Option<String>) -> Result<Vec<PublicKey>, String> {
    let test_key = overrides::in_debug(var(overrides::KEY));
    signature::trusted_keys(test_key.as_deref()).map_err(|error| format!("{}: {error}", overrides::KEY))
}

/// The release file name for `target`, made by `naming` as the updater and the release look for it, so the release
/// workflow never spells it out.
fn asset(tool: &mut Tool<'_>, name: &str, naming: fn(&str, &str) -> String) -> Result<(), String> {
    let known =
        target::known(name).ok_or_else(|| format!("{name} isn't a release target: {}", target::TARGETS.join(", ")))?;
    writeln!(tool.out, "{}", naming(VERSION, known)).map_err(|error| error.to_string())
}

fn read(asset: &str) -> Result<Vec<u8>, String> {
    platform::read(Path::new(asset)).map_err(|error| format!("cannot read {asset}: {error}"))
}

fn file_name(asset: &str) -> String {
    Path::new(asset).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn signature_path(asset: &str) -> PathBuf {
    PathBuf::from(format!("{asset}.minisig"))
}
