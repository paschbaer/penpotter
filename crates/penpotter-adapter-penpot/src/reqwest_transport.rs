//! Concrete HTTPS transport for the Penpot REST API (blocking reqwest with
//! rustls). It performs exactly one `POST` per call, sends the access token as
//! `Authorization: Token <token>` and decodes the answer.
//!
//! Failure mapping:\n//! - a timeout becomes [`TransportError::Timeout`] (retryable upstream),
//! - any other transport failure becomes [`TransportError::Unavailable`],
//! - a 2xx answer with an undecodable body becomes
//!   [`TransportError::Protocol`]; a non-2xx body is kept as a string so the
//!   response mapper can report the excerpt.

use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde_json::Value;

use crate::transport::{PenpotHttp, PenpotRequest, PenpotResponse, TransportError};

/// Timeout applied when the caller does not configure one.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Environment variable overriding the per-request timeout (milliseconds).
pub const TIMEOUT_ENV: &str = "PENPOTTER_PENPOT_TIMEOUT_MS";

/// Resolves the timeout: a positive number of milliseconds wins, anything
/// else (absent, blank, unparsable, zero) falls back to [`DEFAULT_TIMEOUT`].
pub fn resolve_timeout(raw: Option<&str>) -> Duration {
    raw.and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map(Duration::from_millis)
        .unwrap_or(DEFAULT_TIMEOUT)
}

/// Resolves the timeout through an injected lookup (testable).
pub fn timeout_from_lookup<F>(lookup: F) -> Duration
where
    F: Fn(&str) -> Option<String>,
{
    resolve_timeout(lookup(TIMEOUT_ENV).as_deref())
}

/// Resolves the timeout from the process environment.
pub fn timeout_from_env() -> Duration {
    timeout_from_lookup(|key| std::env::var(key).ok())
}

/// [`PenpotHttp`] implementation over blocking reqwest.
pub struct ReqwestTransport {
    client: Client,
}

impl ReqwestTransport {
    /// Builds the client with the given per-request timeout.
    pub fn new(timeout: Duration) -> Result<Self, TransportError> {
        let client = Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|error| TransportError::Unavailable(format!("http client: {error}")))?;
        Ok(Self { client })
    }

    /// Builds the client with [`DEFAULT_TIMEOUT`].
    pub fn with_default_timeout() -> Result<Self, TransportError> {
        Self::new(DEFAULT_TIMEOUT)
    }
}

impl PenpotHttp for ReqwestTransport {
    fn post_json(&self, request: &PenpotRequest) -> Result<PenpotResponse, TransportError> {
        let authorization =
            HeaderValue::from_str(&format!("Token {}", request.token)).map_err(|error| {
                TransportError::Unavailable(format!(
                    "access token is not a valid header value: {error}"
                ))
            })?;
        let response = self
            .client
            .post(&request.url)
            .header(AUTHORIZATION, authorization)
            .header(CONTENT_TYPE, "application/json")
            .body(request.body.to_string())
            .send()
            .map_err(|error| classify(&error))?;
        let status = response.status().as_u16();
        let text = response.text().map_err(|error| classify(&error))?;
        let body = decode_body(status, &text)?;
        Ok(PenpotResponse { status, body })
    }
}

fn classify(error: &reqwest::Error) -> TransportError {
    if error.is_timeout() {
        TransportError::Timeout(error.to_string())
    } else {
        TransportError::Unavailable(error.to_string())
    }
}

fn decode_body(status: u16, text: &str) -> Result<Value, TransportError> {
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    match serde_json::from_str(text) {
        Ok(value) => Ok(value),
        Err(_) if (200..300).contains(&status) => Err(TransportError::Protocol(format!(
            "penpot answered HTTP {status} with a non-JSON body"
        ))),
        Err(_) => Ok(Value::String(text.to_string())),
    }
}
