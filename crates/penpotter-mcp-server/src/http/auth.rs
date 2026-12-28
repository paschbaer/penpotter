//! Bearer-auth primitives shared by every HTTP endpoint (specs/009 T004).
//!
//! Extracted from `http.rs`; the only semantic change is that `authorized`
//! takes the expected token instead of the whole `HttpState`, so the legacy SSE
//! handlers can reuse the check without depending on the HTTP state type.

use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

pub(crate) fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "unauthorized" })),
    )
        .into_response()
}

pub(crate) fn authorized(expected: Option<&str>, headers: &HeaderMap) -> bool {
    let Some(expected) = expected else {
        return true;
    };
    let provided = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // Timing-safe compare of SHA-256 digests (constant length).
    use sha2::{Digest, Sha256};
    let a = Sha256::digest(provided.as_bytes());
    let b = Sha256::digest(format!("Bearer {expected}").as_bytes());
    a.as_slice() == b.as_slice()
}
