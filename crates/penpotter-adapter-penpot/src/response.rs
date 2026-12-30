//! Response mapping: one Penpot answer becomes either a success tool result
//! or a contract error.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::transport::{PenpotResponse, TransportError};

/// Characters kept from a non-Penpot error body before it is truncated.
const EXCERPT_CHARS: usize = 300;

/// Maps a decoded Penpot response onto an MCP tool result.
///
/// A 2xx answer is returned verbatim as JSON text; anything else becomes a
/// typed error. Unauthorized is never retryable, 5xx and 429 are retryable.
pub fn map_response(response: &PenpotResponse) -> Result<Value, PenpotterError> {
    if (200..300).contains(&response.status) {
        return Ok(text_result(&response.body));
    }
    Err(error_for_status(response.status, &response.body))
}

/// Wraps one JSON payload as an MCP tool result.
pub fn text_result(payload: &Value) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": payload.to_string(),
        }],
    })
}

/// Builds the error for a non-2xx status.
pub fn error_for_status(status: u16, body: &Value) -> PenpotterError {
    let message = penpot_message(status, body);
    match status {
        401 | 403 => PenpotterError::new(ErrorCode::UpstreamUnauthorized, message, false),
        429 => PenpotterError::new(ErrorCode::UpstreamFailed, message, true),
        s if s >= 500 => PenpotterError::new(ErrorCode::UpstreamFailed, message, true),
        _ => PenpotterError::new(ErrorCode::UpstreamFailed, message, false),
    }
}

/// Adds the requested URL to an upstream error message so a misconfigured
/// origin or path prefix is diagnosable (the URL never carries the token).
pub fn with_url(mut error: PenpotterError, url: &str) -> PenpotterError {
    if matches!(
        error.code,
        ErrorCode::UpstreamFailed | ErrorCode::UpstreamUnauthorized
    ) {
        error.message = format!("{} (POST {url})", error.message);
    }
    error
}

/// Projects a transport failure into the contract error space.
pub fn from_transport_error(error: TransportError) -> PenpotterError {
    match error {
        TransportError::Unavailable(reason) => {
            PenpotterError::new(ErrorCode::TransportUnavailable, reason, false)
        }
        TransportError::Timeout(reason) => {
            PenpotterError::new(ErrorCode::UpstreamFailed, reason, true)
        }
        TransportError::Protocol(reason) => {
            PenpotterError::new(ErrorCode::UpstreamFailed, reason, false)
        }
        TransportError::TooLarge(reason) => {
            PenpotterError::new(ErrorCode::UpstreamFailed, reason, false)
        }
    }
}

/// Characters kept from Penpot's malli `explain` before it is truncated.
const EXPLAIN_CHARS: usize = 400;

/// Penpot errors carry `type`, `code` and an optional `hint`; anything else is
/// reported as a truncated body excerpt. A validation answer also carries a
/// malli `explain` naming the failing schema path — a bounded excerpt of it is
/// appended, so a rejected payload is diagnosable without a raw probe.
fn penpot_message(status: u16, body: &Value) -> String {
    let kind = body.get("type").and_then(Value::as_str);
    let code = body.get("code").and_then(Value::as_str);
    let hint = body.get("hint").and_then(Value::as_str);
    if let (Some(kind), Some(code)) = (kind, code) {
        let mut message = match hint {
            Some(hint) => format!("penpot {kind}: {code} ({hint})"),
            None => format!("penpot {kind}: {code}"),
        };
        if let Some(explain) = body.get("explain").and_then(Value::as_str) {
            let excerpt: String = explain.chars().take(EXPLAIN_CHARS).collect();
            message.push_str(&format!(" — {excerpt}"));
        }
        return message;
    }
    let excerpt: String = body.to_string().chars().take(EXCERPT_CHARS).collect();
    format!("penpot answered HTTP {status}: {excerpt}")
}
