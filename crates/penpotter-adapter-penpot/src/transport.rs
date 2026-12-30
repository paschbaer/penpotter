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
    /// How the body bytes are encoded — plain JSON or Transit JSON.
    pub encoding: BodyEncoding,
    /// Which media type the answer is requested in.
    pub accept: BodyEncoding,
}

/// The media type a request body is sent in. Penpot's own frontend speaks
/// Transit; the geometry records (`Rect`, `Point`) only survive a `mod-obj`
/// change in that encoding (see the `transit` module).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BodyEncoding {
    #[default]
    Json,
    Transit,
}

impl BodyEncoding {
    /// The `Content-Type` header value for this encoding.
    pub fn content_type(self) -> &'static str {
        match self {
            BodyEncoding::Json => "application/json",
            BodyEncoding::Transit => "application/transit+json",
        }
    }
}

impl std::fmt::Debug for PenpotRequest {
    /// The access token never appears in diagnostics.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PenpotRequest")
            .field("url", &self.url)
            .field("token", &"<redacted>")
            .field("encoding", &self.encoding)
            .field("accept", &self.accept)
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

/// One raw request body: the resolved URL, the token, the content type and
/// the body bytes — for the multipart upload the media RPC needs.
#[derive(Clone, PartialEq, Eq)]
pub struct RawRequest {
    pub url: String,
    pub token: String,
    pub content_type: String,
    pub body: Vec<u8>,
}

impl std::fmt::Debug for RawRequest {
    /// The access token never appears in diagnostics.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawRequest")
            .field("url", &self.url)
            .field("token", &"<redacted>")
            .field("content_type", &self.content_type)
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// Port: sends one JSON request and returns the decoded response.
pub trait PenpotHttp: Send + Sync {
    fn post_json(&self, request: &PenpotRequest) -> Result<PenpotResponse, TransportError>;

    /// Sends one pre-encoded body (a multipart upload). A transport that does
    /// not support raw bodies answers [`TransportError::Unavailable`].
    fn post_raw(&self, _request: &RawRequest) -> Result<PenpotResponse, TransportError> {
        Err(TransportError::Unavailable(
            "this transport cannot send raw request bodies".to_string(),
        ))
    }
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
