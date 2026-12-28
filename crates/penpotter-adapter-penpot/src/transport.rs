//! The HTTP port the adapter depends on.
//!
//! The adapter never opens a socket itself: a concrete client (with TLS)
//! implements [`PenpotHttp`] and is wired at the composition root. Tests use a
//! recording fake implementing the same port.

use serde_json::Value;

/// One Penpot RPC request: the resolved URL, the access token and the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenpotRequest {
    pub url: String,
    pub token: String,
    pub body: Value,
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
}

/// Port: sends one JSON request and returns the decoded response.
pub trait PenpotHttp: Send + Sync {
    fn post_json(&self, request: &PenpotRequest) -> Result<PenpotResponse, TransportError>;
}

/// Placeholder transport for a build without a TLS-capable HTTP client: every
/// call fails with [`TransportError::Unavailable`].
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
