//! The HTTP port the adapter depends on.
//!
//! The adapter's mapping layer never opens a socket itself: a concrete client
//! (with TLS) implements [`PenpotHttp`] and is wired at the composition root.
//! Tests use a recording fake implementing the same port.

use serde_json::Value;

/// One Penpot RPC request: the resolved URL, the access token and the body.
#[derive(Clone, PartialEq, Eq)]
pub struct PenpotRequest {
    pub url: String,
    pub token: String,
    pub body: Value,
}

impl std::fmt::Debug for PenpotRequest {
    /// The access token never appears in diagnostics.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PenpotRequest")
            .field("url", &self.url)
            .field("token", &"<redacted>")
            .field("body", &self.body)
            .finish()
    }
}

/// One Penpot response: the HTTP status and the decoded JSON body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenpotResponse {
    pub status: u16,
    pub body: Value,
}

/// Why a request never produced an HTTP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    /// No client is wired (or the client cannot reach the host).
    Unavailable(String),
    /// The request timed out before a response arrived.
    Timeout(String),
    /// The response could not be decoded.
    Protocol(String),
    /// The response body exceeded the configured size limit.
    TooLarge(String),
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportError::Unavailable(reason) => write!(f, "transport unavailable: {reason}"),
            TransportError::Timeout(reason) => write!(f, "transport timeout: {reason}"),
            TransportError::Protocol(reason) => write!(f, "transport protocol error: {reason}"),
            TransportError::TooLarge(reason) => write!(f, "transport response too large: {reason}"),
        }
    }
}

impl std::error::Error for TransportError {}

/// Port: sends one JSON request and returns the decoded response.
pub trait PenpotHttp: Send + Sync {
    fn post_json(&self, request: &PenpotRequest) -> Result<PenpotResponse, TransportError>;
}

/// Fallback transport used when no HTTPS client could be constructed: every
/// call fails with [`TransportError::Unavailable`] carrying the reason.
#[derive(Debug, Clone)]
pub struct UnavailableTransport {
    reason: String,
}

impl UnavailableTransport {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl PenpotHttp for UnavailableTransport {
    fn post_json(&self, _request: &PenpotRequest) -> Result<PenpotResponse, TransportError> {
        Err(TransportError::Unavailable(self.reason.clone()))
    }
}
