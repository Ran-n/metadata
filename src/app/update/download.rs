/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.895373
+ Revised: 	2026/12/24 23:06:58.853320
*/

//! The verified download. Nothing is fetched before the step above it passes:
//!
//! 1. the `.b3` checksum and the `.minisig` signature, whose statement must be signed by a release key and name this
//!    version, this file and that checksum, all before one byte of the program is requested;
//! 2. the program, streamed into a temporary file in 64 KiB pieces and hashed on the way, within 200 MiB, 60 s without
//!    data and 30 minutes in all;
//! 3. its BLAKE3 hash against the checksum, then the signature against its BLAKE2b-512 hash.
//!
//! On any failure the temporary file is deleted.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use super::check::{Setup, user_agent};
use super::messages::UpdateError;
use crate::app::context::Download;
use crate::model::update::check::Offer;
use crate::model::update::signature::hashes::{self, Hasher};
use crate::model::update::signature::minisign;
use crate::platform::http::{Body, Http, NetError};
use crate::platform::install;

/// The largest program accepted.
pub(super) const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// The checksum and signature files are a line or four.
const SMALL_CAP: u64 = 1024;
/// Waiting longer than this for the next piece gives up.
const IDLE: Duration = Duration::from_secs(60);
/// The whole download gets this long.
const TOTAL: Duration = Duration::from_secs(30 * 60);
/// A small file, or the checksum and signature, gets this long.
const SMALL_TIMEOUT: Duration = Duration::from_secs(30);
const CHUNK: usize = 64 * 1024;
/// The start of every download's file name.
pub(in crate::app) const PREFIX: &str = "metadata-update-";
/// A download older than this is a leftover: the download limit plus 10 minutes.
pub(in crate::app) const LEFTOVER_AGE: Duration = Duration::from_secs(40 * 60);

/// The size and time a download may take.
#[derive(Debug, Clone, Copy)]
struct Limits {
    max_bytes: u64,
    total: Duration,
}

/// The real download's limits.
const LIMITS: Limits = Limits { max_bytes: MAX_BYTES, total: TOTAL };

/// Where a download's pieces come from: an HTTP answer, or a test's canned pieces.
trait Chunks {
    /// The declared length, when there is one.
    fn length(&self) -> Option<u64>;
    /// Fills the start of `buffer` with the next piece and says how much; `0` at the end.
    fn next_chunk(&mut self, buffer: &mut [u8]) -> Result<usize, NetError>;
}

impl Chunks for Body {
    fn length(&self) -> Option<u64> {
        self.length
    }

    fn next_chunk(&mut self, buffer: &mut [u8]) -> Result<usize, NetError> {
        self.read_chunk(buffer)
    }
}

/// Reports bytes received and the declared size.
pub(in crate::app) type Progress<'a> = &'a mut dyn FnMut(u64, Option<u64>);

/// Downloads and checks `offer`'s program; returns the temporary file holding it, with its proof.
pub(in crate::app) fn fetch(setup: &Setup, offer: &Offer, progress: Progress<'_>) -> Result<Download, UpdateError> {
    let version = offer.release.version.to_string();
    let failed = |why: NetError| UpdateError::Download {
        version: version.clone(),
        why: why.to_string(),
        page: offer.release.page.clone(),
    };
    let small = Http::new(&user_agent(), SMALL_TIMEOUT, setup.scheme).map_err(failed)?;
    let checksum = small.get(&offer.checksum.url, "text/plain, */*", SMALL_CAP).map_err(failed)?;
    let expected = hashes::parse_b3(&String::from_utf8_lossy(&checksum))
        .ok_or_else(|| failed(NetError::Other("its checksum file can't be read".to_owned())))?;
    let signature_file = small.get(&offer.signature.url, "text/plain, */*", SMALL_CAP).map_err(failed)?;
    let not_signed = |_| UpdateError::NotSigned(version.clone());
    let signature_text = String::from_utf8_lossy(&signature_file).into_owned();
    let signature = minisign::parse(&signature_text).map_err(not_signed)?;
    let statement = minisign::statement(&version, &offer.binary.name, &expected);
    let key = minisign::accept(&signature, &setup.keys, &statement).map_err(not_signed)?;
    let big = Http::new(&user_agent(), IDLE, setup.scheme).map_err(failed)?;
    let body = big.open(&offer.binary.url, "application/octet-stream").map_err(failed)?;
    if body.length.is_some_and(|length| length > MAX_BYTES) {
        return Err(failed(NetError::TooLarge));
    }
    let folder = setup.dir.join("updates");
    let (file, path) = install::create_temp(&folder, PREFIX)
        .map_err(|error| failed(NetError::Other(format!("cannot make the download file: {error}"))))?;
    let received = stream(body, file, LIMITS, progress).map_err(failed);
    let checked = received.and_then(|got| {
        if got.blake3 != expected {
            return Err(UpdateError::Checksum(version.clone()));
        }
        minisign::check_file(&signature, &key, &got.blake2b).map_err(not_signed)
    });
    match checked {
        Ok(()) => Ok(Download { path, version, blake3: expected, signature: signature_text }),
        Err(error) => Err(discard(&path, error)),
    }
}

/// Copies `body` into `file`, hashing it, within `limits`; returns the hashes.
fn stream(
    mut body: impl Chunks,
    mut file: impl Write + Synced,
    limits: Limits,
    progress: Progress<'_>,
) -> Result<hashes::Hashes, NetError> {
    let started = Instant::now();
    let (mut hasher, mut buffer, mut total) = (Hasher::new(), vec![0; CHUNK], 0_u64);
    let disk = |error: std::io::Error| NetError::Other(format!("the download couldn't be saved: {error}"));
    loop {
        let read = body.next_chunk(&mut buffer)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > limits.max_bytes {
            return Err(NetError::TooLarge);
        }
        if started.elapsed() > limits.total {
            return Err(NetError::TimedOut);
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read]).map_err(disk)?;
        progress(total, body.length());
    }
    file.synced().map_err(disk)?;
    if body.length().is_some_and(|length| length != total) {
        return Err(NetError::Other("the download ended early".to_owned()));
    }
    Ok(hasher.finish())
}

/// A file that can be flushed to disk.
trait Synced {
    fn synced(&mut self) -> std::io::Result<()>;
}

impl Synced for File {
    fn synced(&mut self) -> std::io::Result<()> {
        self.sync_all()
    }
}

/// Deletes the download at `path` and returns `error`, naming the file too if it couldn't be deleted.
fn discard(path: &Path, error: UpdateError) -> UpdateError {
    match (install::remove_file(path), error) {
        (Ok(()), error) => error,
        (Err(also), UpdateError::Download { version, why, page }) => UpdateError::Download {
            version,
            why: format!("{why}; {} couldn't be deleted: {also}", path.display()),
            page,
        },
        (Err(_), error) => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Canned pieces, each `size` bytes, with a declared length.
    struct Canned {
        pieces: Vec<usize>,
        length: Option<u64>,
    }

    impl Chunks for Canned {
        fn length(&self) -> Option<u64> {
            self.length
        }

        fn next_chunk(&mut self, buffer: &mut [u8]) -> Result<usize, NetError> {
            Ok(if self.pieces.is_empty() { 0 } else { self.pieces.remove(0).min(buffer.len()) })
        }
    }

    impl Synced for Vec<u8> {
        fn synced(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn streamed(pieces: Vec<usize>, length: Option<u64>, limits: Limits) -> Result<u64, NetError> {
        let mut seen = 0;
        let mut progress = |got: u64, _: Option<u64>| seen = got;
        stream(Canned { pieces, length }, Vec::new(), limits, &mut progress).map(|_| seen)
    }

    const ROOMY: Limits = Limits { max_bytes: 100, total: Duration::from_secs(60) };

    #[test]
    fn a_download_within_its_limits_is_hashed_and_reported() {
        assert_eq!(streamed(vec![10, 20], Some(30), ROOMY), Ok(30));
        assert_eq!(streamed(vec![10, 20], None, ROOMY), Ok(30));
    }

    #[test]
    fn going_past_the_size_or_the_time_or_ending_early_fails() {
        assert_eq!(streamed(vec![60, 60], None, ROOMY), Err(NetError::TooLarge));
        let no_time = Limits { max_bytes: 100, total: Duration::ZERO };
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(streamed(vec![10], None, no_time), Err(NetError::TimedOut));
        let short = streamed(vec![10], Some(30), ROOMY);
        assert_eq!(short, Err(NetError::Other("the download ended early".to_owned())));
    }

    #[test]
    fn a_download_that_cannot_be_deleted_is_named_in_the_error() {
        let folder = tempfile::tempdir().expect("a folder");
        let failed = || UpdateError::Download { version: "1.0.0".into(), why: "it broke".into(), page: "p".into() };
        match discard(folder.path(), failed()) {
            UpdateError::Download { why, .. } => assert!(why.starts_with("it broke; "), "{why}"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(discard(folder.path(), UpdateError::NoCacheFolder), UpdateError::NoCacheFolder));
    }
}
