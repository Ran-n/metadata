/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.058517
+ Revised: 	2026/11/29 20:09:39.257502
*/

//! The release keys and the forms a key is written in.
//!
//! - [`minisign`]: signature files in minisign's format, written by `metadata-sign` and checked by the updater.
//! - [`hashes`]: the BLAKE3 and BLAKE2b-512 hashes of a file, computed in one pass.
//!
//! A public key is 32 bytes, written as 64 hex characters (the form compiled in here) or in minisign's form, base64
//! of `"Ed"`, the key ID and the key (56 characters starting `RW`). The key ID is the first 8 bytes of the key's
//! BLAKE3 hash, so it never needs storing. A secret key is one line of hex, so it fits in a password manager and can be
//! piped in.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::SigningKey;

pub mod hashes;
pub mod minisign;

/// An Ed25519 public key.
pub type PublicKey = [u8; 32];
/// An Ed25519 secret key (its seed).
pub type SecretKey = [u8; 32];
/// The first 8 bytes of a public key's BLAKE3 hash.
pub type KeyId = [u8; 8];

/// The keys releases are signed with, in hex: the signing key first, then the backup kept apart from it. A signature
/// by either is accepted.
pub const RELEASE_KEYS: [&str; 2] = [
    "d8e0e81cac0da7f59044ee82e2976f219e2124793e17a6b122d7c423f7093872",
    "3843ca76aa1da4e4c20292752df26daf1c5c7dbbca593f45d6d5d6ff56676837",
];

/// The prefix of a public key in minisign's form: Ed25519.
const PUBLIC_PREFIX: &[u8; 2] = b"Ed";

/// Why a key couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    Empty,
    /// Neither 64 hex characters nor a minisign public key.
    Unreadable,
    /// A minisign public key whose key ID isn't this key's.
    WrongId,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "the key is empty",
            Self::Unreadable => "the key is neither 64 hex characters nor a minisign public key",
            Self::WrongId => "the minisign key's ID doesn't belong to its key",
        })
    }
}

/// The built-in release keys.
pub fn release_keys() -> Vec<PublicKey> {
    RELEASE_KEYS.iter().filter_map(|key| parse_public(key).ok()).collect()
}

/// The keys a signature is checked against: only `test_key` when a test names one, else the built-in ones.
pub fn trusted_keys(test_key: Option<&str>) -> Result<Vec<PublicKey>, KeyError> {
    match test_key {
        Some(key) => parse_public(key).map(|key| vec![key]),
        None => Ok(release_keys()),
    }
}

/// The key ID of `key`.
pub fn key_id(key: &PublicKey) -> KeyId {
    let hash = blake3::hash(key);
    let mut id = [0; 8];
    id.copy_from_slice(&hash.as_bytes()[..8]);
    id
}

/// `key` in minisign's form.
pub fn minisign_public(key: &PublicKey) -> String {
    let bytes: Vec<u8> = PUBLIC_PREFIX.iter().chain(&key_id(key)).chain(key).copied().collect();
    STANDARD.encode(bytes)
}

/// A public key in hex or in minisign's form, spaces and line breaks around it ignored.
pub fn parse_public(text: &str) -> Result<PublicKey, KeyError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(KeyError::Empty);
    }
    if let Some(key) = unhex(text).and_then(|bytes| PublicKey::try_from(bytes).ok()) {
        return Ok(key);
    }
    let bytes = STANDARD.decode(text).map_err(|_| KeyError::Unreadable)?;
    let (Some(prefix), Some(id), Some(key)) = (bytes.get(..2), bytes.get(2..10), bytes.get(10..)) else {
        return Err(KeyError::Unreadable);
    };
    if prefix != PUBLIC_PREFIX {
        return Err(KeyError::Unreadable);
    }
    let key = PublicKey::try_from(key).map_err(|_| KeyError::Unreadable)?;
    if id == key_id(&key) { Ok(key) } else { Err(KeyError::WrongId) }
}

/// A secret key: 64 hex characters, spaces and line breaks around them ignored.
pub fn parse_secret(text: &str) -> Result<SecretKey, KeyError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(KeyError::Empty);
    }
    unhex(text).and_then(|bytes| SecretKey::try_from(bytes).ok()).ok_or(KeyError::Unreadable)
}

/// The public key of `secret`.
pub fn public_of(secret: &SecretKey) -> PublicKey {
    SigningKey::from_bytes(secret).verifying_key().to_bytes()
}

/// `bytes` as lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes `text` spells in hex (either case); `None` for anything else.
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: SecretKey = [7; 32];

    #[test]
    fn a_key_reads_back_from_hex_and_from_minisign_form() {
        let key = public_of(&SECRET);
        assert_eq!(parse_public(&hex(&key)), Ok(key));
        assert_eq!(parse_public(&hex(&key).to_uppercase()), Ok(key));
        let minisign = minisign_public(&key);
        assert!(minisign.starts_with("RW") && minisign.len() == 56, "{minisign}");
        assert_eq!(parse_public(&format!("  {minisign}\r\n")), Ok(key));
    }

    #[test]
    fn unreadable_keys_are_named() {
        let key = public_of(&SECRET);
        let mut wrong_id: Vec<u8> = PUBLIC_PREFIX.iter().chain(&[0; 8]).chain(&key).copied().collect();
        assert_eq!(parse_public(&STANDARD.encode(&wrong_id)), Err(KeyError::WrongId));
        wrong_id[0] = b'X';
        let cases = [
            (String::new(), KeyError::Empty),
            ("  ".to_owned(), KeyError::Empty),
            ("abc".to_owned(), KeyError::Unreadable),
            (hex(&key[..31]), KeyError::Unreadable),
            (STANDARD.encode(&wrong_id), KeyError::Unreadable),
            (STANDARD.encode(b"Ed12345678short"), KeyError::Unreadable),
        ];
        for (text, error) in cases {
            assert_eq!(parse_public(&text), Err(error), "{text}");
        }
    }

    #[test]
    fn key_errors_read_as_sentences() {
        assert_eq!(KeyError::Empty.to_string(), "the key is empty");
        assert_eq!(KeyError::WrongId.to_string(), "the minisign key's ID doesn't belong to its key");
        assert!(KeyError::Unreadable.to_string().starts_with("the key is neither"));
    }

    #[test]
    fn secret_keys_are_hex_only() {
        assert_eq!(parse_secret(&format!("{}\n", hex(&SECRET))), Ok(SECRET));
        assert_eq!(parse_secret(""), Err(KeyError::Empty));
        assert_eq!(parse_secret(&minisign_public(&public_of(&SECRET))), Err(KeyError::Unreadable));
        assert_eq!(parse_secret(&hex(&[1; 31])), Err(KeyError::Unreadable));
    }

    #[test]
    fn the_key_id_is_the_start_of_the_keys_blake3_hash() {
        let key = public_of(&SECRET);
        assert_eq!(key_id(&key)[..], blake3::hash(&key).as_bytes()[..8]);
    }

    #[test]
    fn hex_round_trips_and_refuses_odd_or_foreign_text() {
        assert_eq!(unhex(&hex(&[0, 15, 255])), Some(vec![0, 15, 255]));
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex("zz"), None);
        assert_eq!(unhex("éé"), None);
    }

    #[test]
    fn the_built_in_keys_are_valid_and_distinct() {
        let keys = release_keys();
        assert_eq!(keys.len(), RELEASE_KEYS.len(), "every built-in key reads");
        assert_ne!(keys[0], keys[1]);
        for key in &keys {
            assert!(ed25519_dalek::VerifyingKey::from_bytes(key).is_ok_and(|key| !key.is_weak()), "{}", hex(key));
        }
    }
}
