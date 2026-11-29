/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.127592
+ Revised: 	2026/11/29 20:09:39.543051
*/

//! The two hashes a release file is checked with, computed in one pass: BLAKE3 (published in the `.b3` file and the
//! signed statement) and BLAKE2b-512 (what minisign's prehashed signature covers).

use blake2::{Blake2b512, Digest};

/// A file's two hashes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes {
    /// Lowercase hex.
    pub blake3: String,
    pub blake2b: [u8; 64],
}

/// Hashes bytes as they arrive.
#[derive(Default)]
pub struct Hasher {
    blake3: blake3::Hasher,
    blake2b: Blake2b512,
}

impl Hasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.blake3.update(bytes);
        self.blake2b.update(bytes);
    }

    pub fn finish(self) -> Hashes {
        let mut blake2b = [0; 64];
        blake2b.copy_from_slice(&self.blake2b.finalize());
        Hashes { blake3: self.blake3.finalize().to_hex().to_string(), blake2b }
    }
}

/// Both hashes of `bytes`.
pub fn of(bytes: &[u8]) -> Hashes {
    let mut hasher = Hasher::new();
    hasher.update(bytes);
    hasher.finish()
}

/// The hash a `.b3` file holds, in lowercase: the first 64 characters of its first line, which must be hex (either
/// case), as `b3sum` writes them.
pub fn parse_b3(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    let hash = first.get(..64)?;
    let ends = first[64..].is_empty() || first[64..].starts_with(char::is_whitespace);
    (ends && hash.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_vectors_pin_both_hashes() {
        let hashes = of(b"abc");
        assert_eq!(hashes.blake3, "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
        assert_eq!(
            super::super::hex(&hashes.blake2b),
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1\
             7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
    }

    #[test]
    fn hashing_in_pieces_equals_hashing_at_once() {
        let mut hasher = Hasher::new();
        hasher.update(b"a");
        hasher.update(b"bc");
        assert_eq!(hasher.finish(), of(b"abc"));
    }

    #[test]
    fn a_b3sum_line_gives_its_hash_in_lowercase() {
        let hash = "6437B3AC38465133FFB63B75273A8DB548C558465D79DB03FD359C6CD5BD9D85";
        assert_eq!(parse_b3(&format!("{hash}  file\n")), Some(hash.to_lowercase()));
        assert_eq!(parse_b3(hash), Some(hash.to_lowercase()));
        assert_eq!(parse_b3(&format!("{hash}\r\nmore")), Some(hash.to_lowercase()));
    }

    #[test]
    fn anything_else_is_not_a_b3sum_line() {
        let hash = "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85";
        for bad in [String::new(), "short".to_owned(), format!("{}g  f", &hash[..63]), format!("{hash}0  f")] {
            assert_eq!(parse_b3(&bad), None, "{bad}");
        }
        assert_eq!(parse_b3(&format!("\n{hash}")), None);
    }
}
