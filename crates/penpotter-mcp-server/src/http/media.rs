//! Request media-type gates for `POST /mcp` (specs/009 T004, moved verbatim).

use axum::http::{HeaderMap, StatusCode};

/// B6-F1: mirrors the SDK `handlePostRequest` header gates.
/// Accept is a comma-separated list checked by substring — the SDK comment
/// pins this as intended semantics (`acceptHeader.includes(...)`); the
/// Content-Type gate parses the media-type essence (`isJsonContentType` in
/// `shared/mediaType.js`), never a substring match of the raw header.
pub(crate) fn validate_request_media(
    headers: &HeaderMap,
) -> Result<(), (StatusCode, &'static str)> {
    let accept = headers
        .get(axum::http::header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // Gate: !accept?.includes('application/json') || !accept.includes('text/event-stream')
    if !(accept.contains("application/json") && accept.contains("text/event-stream")) {
        return Err((
            StatusCode::NOT_ACCEPTABLE,
            "Not Acceptable: Client must accept both application/json and text/event-stream",
        ));
    }
    if !is_json_content_type(
        headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
    ) {
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Unsupported Media Type: Content-Type must be application/json",
        ));
    }
    Ok(())
}

/// SDK `shared/mediaType.js`: media-type essence of a raw Content-Type value
/// (lowercased `type/subtype`, parameters ignored). A missing or empty header
/// has no essence; malformed parameter sections do not reject a header whose
/// media type is unambiguously `application/json`; a comma in the tail of an
/// unparseable value means joined duplicate headers — ambiguous, no essence.
pub(crate) fn is_json_content_type(header: Option<&str>) -> bool {
    let Some(header) = header else {
        return false;
    };
    let (essence, tail) = match header.split_once(';') {
        Some((e, t)) => (e.trim().to_ascii_lowercase(), t),
        None => (header.trim().to_ascii_lowercase(), ""),
    };
    if essence.is_empty() || tail.contains(',') {
        return false;
    }
    essence == "application/json"
}
