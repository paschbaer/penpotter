//! Change-protocol session: the two RPCs an edit needs — `get-file` to read
//! the revision and `update-file` to apply changes against exactly that
//! revision. No model or argument logic lives here.

use serde_json::{json, Value};

use penpotter_core::PenpotterError;

use crate::config::PenpotConfig;
use crate::files::{self, FileRevision};
use crate::response;
use crate::transport::{PenpotHttp, PenpotRequest};

/// Sends one RPC and returns status plus body without judging the status —
/// probes print Penpot's rejection text verbatim.
pub fn send_raw(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
) -> Result<(u16, Value), PenpotterError> {
    let request = PenpotRequest {
        url: config.endpoint(rpc),
        token: config.token().to_string(),
        body,
    };
    let answered = http
        .post_json(&request)
        .map_err(|error| response::with_url(response::from_transport_error(error), &request.url))?;
    Ok((answered.status, answered.body))
}

/// Sends one RPC and maps a non-2xx answer onto a typed error carrying the
/// URL (never the token).
pub fn send(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
) -> Result<Value, PenpotterError> {
    let url = config.endpoint(rpc);
    let (status, body) = send_raw(http, config, rpc, body)?;
    if (200..300).contains(&status) {
        return Ok(body);
    }
    Err(response::with_url(
        response::error_for_status(status, &body),
        &url,
    ))
}

/// Reads one file (`get-file`).
pub fn get_file(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<Value, PenpotterError> {
    send(http, config, "get-file", json!({ "id": file_id }))
}

/// Applies changes to a file at a known revision (`update-file`).
pub fn update_file(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    session_id: &str,
    revision: &FileRevision,
    changes: &[Value],
) -> Result<Value, PenpotterError> {
    let body = files::update_file_body(
        file_id,
        session_id,
        revision.revn,
        revision.vern,
        changes,
    );
    send(http, config, "update-file", body)
}
