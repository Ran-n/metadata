/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.194793
+ Revised: 	2026/12/24 19:29:57.866812
*/

//! Signature files in minisign's format (<https://jedisct1.github.io/minisign/>), so anyone can check a download
//! with `minisign -Vm <file> -P <key>`:
//!
//! ```text
//! untrusted comment: signature from metadata-sign
//! <base64 of "ED", the key ID and the Ed25519 signature of the file's BLAKE2b-512 hash>
//! trusted comment: metadata-release-v2 version:<version> file:<file name> blake3:<hash>
//! <base64 of the Ed25519 signature of the first signature followed by the trusted comment>
//! ```
//!
//! The trusted comment is the release statement: signing the version and the file name as well as the hash means a
//! genuine older build, or another system's, can't be passed off as the one offered. Only minisign's prehashed mode
//! (`ED`) is written or read.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature as Ed25519, Signer, SigningKey, VerifyingKey};

use super::{KeyId, PublicKey, SecretKey, key_id, public_of};

/// What starts every statement, naming the program and the statement's format.
pub const STATEMENT_TAG: &str = "metadata-release-v2";
/// The first line `metadata-sign` writes.
const UNTRUSTED: &str = "untrusted comment: signature from metadata-sign";
const UNTRUSTED_PREFIX: &str = "untrusted comment:";
const TRUSTED_PREFIX: &str = "trusted comment: ";
/// Prehashed mode: the file's BLAKE2b-512 hash is signed. `Ed`, the legacy mode, signs the file itself.
const PREHASHED: &[u8; 2] = b"ED";
const LEGACY: &[u8; 2] = b"Ed";

/// A signature file, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub key_id: KeyId,
    /// Signs the file's BLAKE2b-512 hash.
    file_signature: [u8; 64],
    /// The release statement.
    pub trusted_comment: String,
    /// Signs `file_signature` followed by `trusted_comment`.
    comment_signature: [u8; 64],
}

/// Why a signature isn't accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigError {
    /// Not a prehashed minisign signature; says what is wrong.
    Unreadable(&'static str),
    /// Well-formed, but no trusted key made it.
    NotSigned,
    /// Signed, but for another version, file or hash.
    WrongStatement,
    /// Signed, but for other bytes than the ones received.
    WrongFile,
    /// A statement must fit on one line.
    LineBreak,
}

impl fmt::Display for SigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "the signature can't be read: {why}"),
            Self::NotSigned => write!(f, "the signature isn't made by a release key"),
            Self::WrongStatement => write!(f, "the signature is for another version or file"),
            Self::WrongFile => write!(f, "the signature doesn't match the file"),
            Self::LineBreak => write!(f, "the statement must be one line"),
        }
    }
}

/// The release statement for `file` of `version` with BLAKE3 hash `blake3` (lowercased).
pub fn statement(version: &str, file: &str, blake3: &str) -> String {
    format!("{STATEMENT_TAG} version:{version} file:{file} blake3:{}", blake3.to_ascii_lowercase())
}

/// What a release statement names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub version: String,
    pub file: String,
    /// Lowercase hex.
    pub blake3: String,
}

/// The statement `text` makes, or `None` when it isn't exactly what [`statement`] writes.
pub fn read_statement(text: &str) -> Option<Statement> {
    let rest = text.strip_prefix(STATEMENT_TAG)?.strip_prefix(" version:")?;
    let (version, rest) = rest.split_once(" file:")?;
    let (file, blake3) = rest.split_once(" blake3:")?;
    (statement(version, file, blake3) == text).then(|| Statement {
        version: version.to_owned(),
        file: file.to_owned(),
        blake3: blake3.to_owned(),
    })
}

/// The signature file for a file with BLAKE2b-512 hash `blake2b`, by `secret`, with `comment` as its statement.
pub fn write(secret: &SecretKey, blake2b: &[u8; 64], comment: &str) -> Result<String, SigError> {
    if comment.contains(['\n', '\r']) {
        return Err(SigError::LineBreak);
    }
    let key = SigningKey::from_bytes(secret);
    let file_signature = key.sign(blake2b).to_bytes();
    let comment_signature = key.sign(&[&file_signature[..], comment.as_bytes()].concat()).to_bytes();
    let first: Vec<u8> = PREHASHED.iter().chain(&key_id(&public_of(secret))).chain(&file_signature).copied().collect();
    let (first, second) = (STANDARD.encode(first), STANDARD.encode(comment_signature));
    Ok(format!("{UNTRUSTED}\n{first}\n{TRUSTED_PREFIX}{comment}\n{second}\n"))
}

/// Reads a signature file; `\r\n` line ends are accepted and the untrusted comment's text is ignored.
pub fn parse(text: &str) -> Result<Signature, SigError> {
    let mut lines = text.lines();
    let mut next = |missing| lines.next().ok_or(SigError::Unreadable(missing));
    if !next("it is empty")?.starts_with(UNTRUSTED_PREFIX) {
        return Err(SigError::Unreadable("it doesn't start with an untrusted comment"));
    }
    let first = decode(next("the signature line is missing")?, 74, "the signature line")?;
    let trusted_comment = next("the trusted comment is missing")?
        .strip_prefix(TRUSTED_PREFIX)
        .ok_or(SigError::Unreadable("the third line isn't a trusted comment"))?
        .to_owned();
    let second = decode(next("the comment's signature is missing")?, 64, "the comment's signature")?;
    match &first[..2] {
        mode if mode == PREHASHED => {}
        mode if mode == LEGACY => return Err(SigError::Unreadable("it is in minisign's legacy mode")),
        _ => return Err(SigError::Unreadable("it isn't an Ed25519 signature")),
    }
    Ok(Signature {
        key_id: first[2..10].try_into().map_err(|_| SigError::Unreadable("the key ID"))?,
        file_signature: first[10..].try_into().map_err(|_| SigError::Unreadable("the signature line"))?,
        trusted_comment,
        comment_signature: second.try_into().map_err(|_| SigError::Unreadable("the comment's signature"))?,
    })
}

/// The trusted key whose ID `signature` names and that signed its comment, when that comment is `expected`. This is
/// the check made before a single byte of the program is downloaded.
pub fn accept(signature: &Signature, keys: &[PublicKey], expected: &str) -> Result<PublicKey, SigError> {
    let key = signer(signature, keys)?;
    if signature.trusted_comment == expected { Ok(key) } else { Err(SigError::WrongStatement) }
}

/// The trusted key whose ID `signature` names and that signed its comment, whatever that comment says.
pub fn signer(signature: &Signature, keys: &[PublicKey]) -> Result<PublicKey, SigError> {
    let signed = [&signature.file_signature[..], signature.trusted_comment.as_bytes()].concat();
    let comment_signature = Ed25519::from_bytes(&signature.comment_signature);
    keys.iter()
        .filter(|key| key_id(key) == signature.key_id)
        .find(|key| verifies(key, &signed, &comment_signature))
        .copied()
        .ok_or(SigError::NotSigned)
}

/// Whether `signature` (accepted for `key`) signs a file with BLAKE2b-512 hash `blake2b`: the check made once the
/// program has arrived.
pub fn check_file(signature: &Signature, key: &PublicKey, blake2b: &[u8; 64]) -> Result<(), SigError> {
    let file_signature = Ed25519::from_bytes(&signature.file_signature);
    if verifies(key, blake2b, &file_signature) { Ok(()) } else { Err(SigError::WrongFile) }
}

/// Strict Ed25519 verification.
fn verifies(key: &PublicKey, message: &[u8], signature: &Ed25519) -> bool {
    VerifyingKey::from_bytes(key).is_ok_and(|key| key.verify_strict(message, signature).is_ok())
}

/// The base64 `line` as exactly `length` bytes; `what` names the line in the error.
fn decode(line: &str, length: usize, what: &'static str) -> Result<Vec<u8>, SigError> {
    let bytes = STANDARD.decode(line.trim()).map_err(|_| SigError::Unreadable(what))?;
    if bytes.len() == length { Ok(bytes) } else { Err(SigError::Unreadable(what)) }
}

#[cfg(test)]
mod tests {
    use super::super::hashes;
    use super::*;

    const SECRET: SecretKey = [3; 32];
    const STRANGER: SecretKey = [4; 32];

    fn signed(bytes: &[u8], comment: &str) -> String {
        write(&SECRET, &hashes::of(bytes).blake2b, comment).expect("signed")
    }

    #[test]
    fn a_signature_is_accepted_for_its_own_statement_key_and_file() {
        let comment = statement("1.0.0", "f", &hashes::of(b"data").blake3);
        let signature = parse(&signed(b"data", &comment)).expect("readable");
        let key = accept(&signature, &[public_of(&SECRET)], &comment).expect("accepted");
        assert_eq!(check_file(&signature, &key, &hashes::of(b"data").blake2b), Ok(()));
        assert_eq!(check_file(&signature, &key, &hashes::of(b"other").blake2b), Err(SigError::WrongFile));
    }

    #[test]
    fn another_statement_or_a_strangers_key_is_refused() {
        let hash = hashes::of(b"data").blake3;
        let comment = statement("1.0.0", "f", &hash);
        let signature = parse(&signed(b"data", &comment)).expect("readable");
        let keys = [public_of(&SECRET)];
        for other in [statement("1.0.1", "f", &hash), statement("1.0.0", "g", &hash), statement("1.0.0", "f", "00")] {
            assert_eq!(accept(&signature, &keys, &other), Err(SigError::WrongStatement), "{other}");
        }
        assert_eq!(accept(&signature, &[public_of(&STRANGER)], &comment), Err(SigError::NotSigned));
    }

    #[test]
    fn either_trusted_key_is_enough() {
        let comment = statement("1.0.0", "f", "ab");
        let signature = parse(&signed(b"x", &comment)).expect("readable");
        let keys = [public_of(&STRANGER), public_of(&SECRET)];
        assert_eq!(accept(&signature, &keys, &comment), Ok(public_of(&SECRET)));
        assert_eq!(accept(&signature, &keys[..1], &comment), Err(SigError::NotSigned));
    }

    #[test]
    fn the_hash_case_in_the_statement_does_not_matter() {
        assert_eq!(statement("1", "f", "ABcd"), "metadata-release-v2 version:1 file:f blake3:abcd");
    }

    #[test]
    fn a_statement_reads_back_and_nothing_else_does() {
        let read = read_statement(&statement("1.0.0", "f", "ab")).expect("a statement");
        assert_eq!((read.version.as_str(), read.file.as_str(), read.blake3.as_str()), ("1.0.0", "f", "ab"));
        for text in ["", "metadata-release-v1 version:1 file:f blake3:ab", "metadata-release-v2 version:1 file:f"] {
            assert_eq!(read_statement(text), None, "{text}");
        }
        assert_eq!(read_statement("metadata-release-v2 version:1 file:f blake3:AB"), None);
    }

    #[test]
    fn crlf_and_another_untrusted_comment_change_nothing() {
        let comment = statement("1.0.0", "f", "ab");
        let text = signed(b"x", &comment).replacen("from metadata-sign", "anything at all", 1).replace('\n', "\r\n");
        let signature = parse(&text).expect("readable");
        assert!(accept(&signature, &[public_of(&SECRET)], &comment).is_ok());
    }

    #[test]
    fn a_changed_key_id_is_refused() {
        let comment = statement("1.0.0", "f", "ab");
        let mut signature = parse(&signed(b"x", &comment)).expect("readable");
        signature.key_id[0] ^= 1;
        assert_eq!(accept(&signature, &[public_of(&SECRET)], &comment), Err(SigError::NotSigned));
    }

    #[test]
    fn parts_of_two_genuine_signatures_cannot_be_mixed() {
        let (one, two) = (statement("1.0.0", "a", "11"), statement("1.0.0", "b", "22"));
        let first = parse(&signed(b"a", &one)).expect("readable");
        let second = parse(&signed(b"b", &two)).expect("readable");
        let mixed = Signature { trusted_comment: two.clone(), ..first.clone() };
        assert_eq!(accept(&mixed, &[public_of(&SECRET)], &two), Err(SigError::NotSigned));
        let mixed = Signature { file_signature: second.file_signature, ..first };
        assert_eq!(accept(&mixed, &[public_of(&SECRET)], &one), Err(SigError::NotSigned));
    }

    #[test]
    fn a_statement_with_a_line_break_is_not_signed() {
        assert_eq!(write(&SECRET, &[0; 64], "a\nb"), Err(SigError::LineBreak));
        assert_eq!(write(&SECRET, &[0; 64], "a\rb"), Err(SigError::LineBreak));
    }

    #[test]
    fn malformed_signatures_are_named() {
        let good = signed(b"x", "c");
        let lines: Vec<&str> = good.lines().collect();
        let legacy = STANDARD.encode([&b"Ed"[..], &[0; 72]].concat());
        let other_algorithm = STANDARD.encode([&b"XX"[..], &[0; 72]].concat());
        let cases = [
            (String::new(), "it is empty"),
            ("hello".to_owned(), "it doesn't start with an untrusted comment"),
            (lines[0].to_owned(), "the signature line is missing"),
            (format!("{}\n!!", lines[0]), "the signature line"),
            (format!("{}\n{}", lines[0], STANDARD.encode([0; 73])), "the signature line"),
            (lines[..2].join("\n"), "the trusted comment is missing"),
            (format!("{}\n{}\nc", lines[0], lines[1]), "the third line isn't a trusted comment"),
            (lines[..3].join("\n"), "the comment's signature is missing"),
            (format!("{}\n{}", lines[..3].join("\n"), STANDARD.encode([0; 63])), "the comment's signature"),
            (format!("{}\n{legacy}\n{}\n{}", lines[0], lines[2], lines[3]), "it is in minisign's legacy mode"),
            (format!("{}\n{other_algorithm}\n{}\n{}", lines[0], lines[2], lines[3]), "it isn't an Ed25519 signature"),
        ];
        for (text, why) in cases {
            assert_eq!(parse(&text), Err(SigError::Unreadable(why)), "{text}");
        }
    }

    #[test]
    fn errors_read_as_sentences() {
        assert_eq!(SigError::NotSigned.to_string(), "the signature isn't made by a release key");
        assert_eq!(SigError::Unreadable("x").to_string(), "the signature can't be read: x");
        assert_eq!(SigError::WrongFile.to_string(), "the signature doesn't match the file");
        assert_eq!(SigError::WrongStatement.to_string(), "the signature is for another version or file");
        assert_eq!(SigError::LineBreak.to_string(), "the statement must be one line");
    }
}
