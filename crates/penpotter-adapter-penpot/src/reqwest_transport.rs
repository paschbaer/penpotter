//! Concrete HTTPS transport for the Penpot REST API (blocking reqwest with
//! rustls). It performs exactly one `POST` per call, sends the access token as
//! `Authorization: Token <token>` and decodes the answer.
//!
//! Failure mapping:
//! - a timeout becomes [`TransportError::Timeout`] (retryable upstream),
//! - any other transport failure becomes [`TransportError::Unavailable`],
//! - an invalid token header becomes [`TransportError::Protocol`] (a
//!   configuration defect, never reported as an unreachable host),
//! - a response body above [`MAX_RESPONSE_BYTES`] becomes
//!   [`TransportError::TooLarge`],
//! - a 2xx answer with an undecodable body becomes [`TransportError::Protocol`];
//!   a non-2xx body is kept as a string so the response mapper can report the
//!   excerpt.
//!
//! `Accept: application/json` is mandatory: Penpot's content negotiation defaults
//! to `application/transit+json`, which this adapter does not decode.
//!
//! Redirects are not followed: this port speaks a JSON-RPC `POST`, and a 3xx
//! would silently turn it into a bodyless `GET`.

use std::io::Read;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::redirect::Policy;
use serde_json::Value;

use crate::transport::{PenpotHttp, PenpotRequest, PenpotResponse, RawRequest, TransportError};

/// Timeout applied when the caller does not configure one.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Lower bound of a configured timeout.
pub const MIN_TIMEOUT: Duration = Duration::from_millis(100);
/// Upper bound of a configured timeout.
pub const MAX_TIMEOUT: Duration = Duration::from_millis(120_000);
/// Maximum response body size read from Penpot.
pub const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
/// Environment variable overriding the per-request timeout (milliseconds).
pub const TIMEOUT_ENV: &str = "PENPOTTER_PENPOT_TIMEOUT_MS";
/// Request header carrying the client name. Penpot's `client-header-check`
/// middleware answers 403 to a command request without it when the
/// `client-header-check-middleware` flag is enabled.
pub const CLIENT_HEADER: &str = "x-client";
/// Value sent in [`CLIENT_HEADER`].
pub const CLIENT_NAME: &str = "penpotter";

/// Resolves the timeout: a positive number of milliseconds wins, clamped to
/// [`MIN_TIMEOUT`]..=[`MAX_TIMEOUT`]; anything else (absent, blank, unparsable,
/// zero) falls back to [`DEFAULT_TIMEOUT`].
pub fn resolve_timeout(raw: Option<&str>) -> Duration {
    raw.and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map(Duration::from_millis)
        .map(|timeout| timeout.clamp(MIN_TIMEOUT, MAX_TIMEOUT))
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
            .redirect(Policy::none())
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
        let authorization = HeaderValue::from_str(&format!("Token {}", request.token))
            .map_err(|_| {
                TransportError::Protocol(
                    "access token is not a valid HTTP header value".to_string(),
                )
            })?;
        let response = self
            .client
            .post(&request.url)
            .header(AUTHORIZATION, authorization)
            .header(CLIENT_HEADER, CLIENT_NAME)
            .header(CONTENT_TYPE, request.encoding.content_type())
            .header(ACCEPT, request.accept.content_type())
            .body(request.body.to_string())
            .send()
            .map_err(|error| classify(&error))?;
        let status = response.status().as_u16();
        let bytes = read_capped(response)?;
        let text = String::from_utf8_lossy(&bytes);
        let body = decode_body(status, &text)?;
        Ok(PenpotResponse { status, body })
    }

    /// Sends one raw body (the multipart upload) and decodes the JSON answer.
    fn post_raw(&self, request: &RawRequest) -> Result<PenpotResponse, TransportError> {
        let authorization = HeaderValue::from_str(&format!("Token {}", request.token))
            .map_err(|_| {
                TransportError::Protocol(
                    "access token is not a valid HTTP header value".to_string(),
                )
            })?;
        let content_type = HeaderValue::from_str(&request.content_type).map_err(|_| {
            TransportError::Protocol("request content type is not a valid header value".to_string())
        })?;
        let response = self
            .client
            .post(&request.url)
            .header(AUTHORIZATION, authorization)
            .header(CLIENT_HEADER, CLIENT_NAME)
            .header(CONTENT_TYPE, content_type)
            .header(ACCEPT, "application/json")
            .body(request.body.clone())
            .send()
            .map_err(|error| classify(&error))?;
        let status = response.status().as_u16();
        let bytes = read_capped(response)?;
        let text = String::from_utf8_lossy(&bytes);
        let body = decode_body(status, &text)?;
        Ok(PenpotResponse { status, body })
    }
}

/// Reads the body up to [`MAX_RESPONSE_BYTES`]; one byte more than the limit
/// proves the overflow without buffering the whole answer.
fn read_capped(response: reqwest::blocking::Response) -> Result<Vec<u8>, TransportError> {
    let mut bytes = Vec::new();
    response
        .take(MAX_RESPONSE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| TransportError::Unavailable(format!("reading response: {error}")))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(TransportError::TooLarge(format!(
            "penpot response exceeds {MAX_RESPONSE_BYTES} bytes"
        )));
    }
    Ok(bytes)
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
