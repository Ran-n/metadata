/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.336175
+ Revised: 	2026/11/29 20:09:41.314524
*/

//! The one HTTP client: HTTPS only (plain HTTP only when a test asks for it), 10 s to connect, redirects followed,
//! and errors as short reasons that carry no URL or header.
//!
//! Requests send only the URL, `Accept` and `User-Agent`: nothing that identifies the user or the machine.

use std::fmt;
use std::io::Read;
use std::sync::Once;
use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::header::{ACCEPT, CONTENT_LENGTH};

/// The longest wait for a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Whether plain `http://` addresses may be used: only for tests against a local server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    HttpsOnly,
    PlainAllowed,
}

/// Why a request failed, as a short reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    TimedOut,
    NotFound,
    Connection,
    TooLarge,
    NotHttps,
    Tls,
    Status(u16),
    /// The client couldn't be made, or the answer couldn't be read; the text says why.
    Other(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut => write!(f, "the request timed out"),
            Self::NotFound => write!(f, "the server couldn't be found"),
            Self::Connection => write!(f, "the connection failed"),
            Self::TooLarge => write!(f, "the answer was too large"),
            Self::NotHttps => write!(f, "the server didn't use HTTPS"),
            Self::Tls => write!(f, "the secure connection failed"),
            Self::Status(code) => write!(f, "the server answered {code}"),
            Self::Other(why) => write!(f, "{why}"),
        }
    }
}

/// An HTTP client with its limits; clones share one connection pool.
#[derive(Clone)]
pub struct Http {
    client: Client,
    scheme: Scheme,
}

/// An answer whose body is read piece by piece.
pub struct Body {
    response: Response,
    /// The declared length, when the server gave one.
    pub length: Option<u64>,
}

impl Http {
    /// A client sending `user_agent`, waiting at most `idle` for each piece of an answer.
    pub fn new(user_agent: &str, idle: Duration, scheme: Scheme) -> Result<Self, NetError> {
        static PROVIDER: Once = Once::new();
        // a second install only fails because one is already in place, which is what is wanted
        PROVIDER.call_once(|| drop(rustls::crypto::ring::default_provider().install_default()));
        let client = Client::builder()
            .user_agent(user_agent)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(idle)
            .https_only(scheme == Scheme::HttpsOnly)
            .no_proxy()
            .build()
            .map_err(|error| NetError::Other(format!("the HTTP client couldn't start: {error}")))?;
        Ok(Self { client, scheme })
    }

    /// The whole answer to `GET url`, refused when longer than `cap` bytes.
    pub fn get(&self, url: &str, accept: &str, cap: u64) -> Result<Vec<u8>, NetError> {
        let mut body = self.open(url, accept)?;
        if body.length.is_some_and(|length| length > cap) {
            return Err(NetError::TooLarge);
        }
        let mut bytes = Vec::new();
        let limit = cap.saturating_add(1);
        body.response.by_ref().take(limit).read_to_end(&mut bytes).map_err(|error| read_error(&error))?;
        if bytes.len() as u64 > cap { Err(NetError::TooLarge) } else { Ok(bytes) }
    }

    /// Starts `GET url` and returns once the headers have arrived with status 200.
    pub fn open(&self, url: &str, accept: &str) -> Result<Body, NetError> {
        if self.scheme == Scheme::HttpsOnly && !url.starts_with("https://") {
            return Err(NetError::NotHttps);
        }
        let response = self.client.get(url).header(ACCEPT, accept).send().map_err(|error| request_error(&error))?;
        if response.status().as_u16() != 200 {
            return Err(NetError::Status(response.status().as_u16()));
        }
        let length = response.headers().get(CONTENT_LENGTH).and_then(|value| value.to_str().ok()?.parse().ok());
        Ok(Body { response, length })
    }
}

impl Body {
    /// Reads the next piece into `buffer`; 0 at the end.
    pub fn read_chunk(&mut self, buffer: &mut [u8]) -> Result<usize, NetError> {
        self.response.read(buffer).map_err(|error| read_error(&error))
    }
}

/// What kind of failure reqwest reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Timeout,
    /// A redirect it refused (to plain HTTP), or an address it couldn't use.
    Refused,
    Connect,
    Other,
}

/// The reason for a failed request, from the error and what caused it.
fn request_error(error: &reqwest::Error) -> NetError {
    let traits = Traits {
        timeout: error.is_timeout(),
        refused: error.is_redirect() || error.is_builder(),
        connect: error.is_connect(),
    };
    reason(kind_of(traits), &causes(error))
}

/// What reqwest says of a failure.
#[derive(Debug, Clone, Copy, Default)]
struct Traits {
    timeout: bool,
    refused: bool,
    connect: bool,
}

/// The kind of failure, a timeout first, then a refusal, then a failed connection.
fn kind_of(traits: Traits) -> Kind {
    if traits.timeout {
        Kind::Timeout
    } else if traits.refused {
        Kind::Refused
    } else if traits.connect {
        Kind::Connect
    } else {
        Kind::Other
    }
}

/// The short reason for a failure of `kind` whose messages, lowercased, are `chain`; an unknown one names the first
/// message, with any address in it removed.
fn reason(kind: Kind, chain: &str) -> NetError {
    let has = |words: &[&str]| words.iter().any(|word| chain.contains(word));
    match kind {
        Kind::Timeout => NetError::TimedOut,
        _ if has(&["timed out"]) => NetError::TimedOut,
        Kind::Refused => NetError::NotHttps,
        _ if has(&["scheme"]) => NetError::NotHttps,
        _ if has(&["dns", "lookup", "resolve"]) => NetError::NotFound,
        _ if has(&["certificate", "tls", "handshake"]) => NetError::Tls,
        Kind::Connect => NetError::Connection,
        Kind::Other => {
            let first = chain.split(" | ").next().unwrap_or_default();
            let without_address = first.split(" (").next().unwrap_or_default();
            NetError::Other(format!("the request failed: {without_address}"))
        }
    }
}

fn read_error(error: &std::io::Error) -> NetError {
    if error.kind() == std::io::ErrorKind::TimedOut || causes(error).contains("timed out") {
        NetError::TimedOut
    } else {
        NetError::Connection
    }
}

/// Every message in the error's chain, lowercased, for telling the reasons apart.
fn causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string().to_lowercase();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(&format!(" | {}", cause.to_string().to_lowercase()));
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_short_and_carry_no_address() {
        let reasons = [
            (NetError::TimedOut, "the request timed out"),
            (NetError::NotFound, "the server couldn't be found"),
            (NetError::Connection, "the connection failed"),
            (NetError::TooLarge, "the answer was too large"),
            (NetError::NotHttps, "the server didn't use HTTPS"),
            (NetError::Tls, "the secure connection failed"),
            (NetError::Status(503), "the server answered 503"),
        ];
        for (error, text) in reasons {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn a_timeout_wins_over_a_refusal_which_wins_over_a_failed_connection() {
        let all = Traits { timeout: true, refused: true, connect: true };
        assert_eq!(kind_of(all), Kind::Timeout);
        assert_eq!(kind_of(Traits { timeout: false, ..all }), Kind::Refused);
        assert_eq!(kind_of(Traits { connect: true, ..Traits::default() }), Kind::Connect);
        assert_eq!(kind_of(Traits::default()), Kind::Other);
    }

    #[test]
    fn each_kind_of_failure_gets_its_short_reason() {
        let cases = [
            (Kind::Timeout, "anything", NetError::TimedOut),
            (Kind::Other, "error | operation timed out", NetError::TimedOut),
            (Kind::Refused, "too many redirects", NetError::NotHttps),
            (Kind::Other, "url scheme is not allowed", NetError::NotHttps),
            (Kind::Connect, "error sending request | dns error | failed to lookup address", NetError::NotFound),
            (Kind::Connect, "error | invalid peer certificate: unknown issuer", NetError::Tls),
            (Kind::Connect, "error | connection refused", NetError::Connection),
            (
                Kind::Other,
                "error decoding response body (http://example.com/x) | eof",
                NetError::Other("the request failed: error decoding response body".into()),
            ),
        ];
        for (kind, chain, reason_given) in cases {
            assert_eq!(reason(kind, chain), reason_given, "{chain}");
        }
    }

    #[test]
    fn a_plain_address_is_refused_without_a_request() {
        let http = Http::new("metadata/test", Duration::from_secs(1), Scheme::HttpsOnly).expect("a client");
        assert_eq!(http.open("http://127.0.0.1:9/", "*/*").err(), Some(NetError::NotHttps));
    }
}
