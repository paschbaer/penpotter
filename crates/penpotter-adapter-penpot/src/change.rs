//! Change-protocol session: the two RPCs an edit needs — `get-file` to read
//! the revision and `update-file` to apply changes against exactly that
//! revision. No model or argument logic lives here.

use serde_json::{json, Value};

use penpotter_core::{ErrorCode, PenpotterError};

use crate::config::PenpotConfig;
use crate::files::{self, FileRevision};
use crate::response;
use crate::transit;
use crate::transport::{BodyEncoding, PenpotHttp, PenpotRequest};

/// Sends one RPC body in the given encoding and returns status plus body
/// without judging the status — probes print Penpot's rejection text verbatim.
fn post(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
    encoding: BodyEncoding,
) -> Result<(u16, Value), PenpotterError> {
    post_with(
        http,
        config,
        rpc,
        body,
        encoding,
        BodyEncoding::Json,
    )
}

/// Sends one RPC body in `encoding` and asks for the answer in `accept`.
fn post_with(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
    encoding: BodyEncoding,
    accept: BodyEncoding,
) -> Result<(u16, Value), PenpotterError> {
    let request = PenpotRequest {
        url: config.endpoint(rpc),
        token: config.token().to_string(),
        body,
        encoding,
        accept,
    };
    let answered = http
        .post_json(&request)
        .map_err(|error| response::with_url(response::from_transport_error(error), &request.url))?;
    Ok((answered.status, answered.body))
}

/// Reads one file with the answer requested as Transit — diagnostics only:
/// the tags in the raw answer show which record tags the deployment's Transit
/// writer emits.
pub fn get_file_transit(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<Value, PenpotterError> {
    let (status, answer) = post_with(
        http,
        config,
        "get-file",
        json!({ "id": file_id }),
        BodyEncoding::Json,
        BodyEncoding::Transit,
    )?;
    if (200..300).contains(&status) {
        return Ok(answer);
    }
    Err(response::with_url(
        response::error_for_status(status, &answer),
        &config.endpoint("get-file"),
    ))
}

/// Sends one RPC and returns status plus body without judging the status —
/// probes print Penpot's rejection text verbatim.
pub fn send_raw(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
) -> Result<(u16, Value), PenpotterError> {
    post(http, config, rpc, body, BodyEncoding::Json)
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

/// Applies changes whose body is Transit-encoded (`application/transit+json`).
/// The answer is still requested as JSON; a non-2xx status becomes a typed
/// error carrying the URL. Used where a plain JSON body cannot carry the
/// change (the geometry records, see the `transit` module).
pub fn update_file_transit(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    session_id: &str,
    revision: &FileRevision,
    changes: &[Value],
) -> Result<Value, PenpotterError> {
    for (key, value) in [("fileId", file_id), ("sessionId", session_id)] {
        if !transit::is_uuid(value) {
            return Err(PenpotterError::new(
                ErrorCode::InvalidArguments,
                format!("update-file: {key} {value} is not a UUID"),
                false,
            ));
        }
    }
    let body = transit::update_file_body(
        file_id,
        session_id,
        revision.revn,
        revision.vern,
        changes,
    );
    let url = config.endpoint("update-file");
    let (status, answer) = post(http, config, "update-file", body, BodyEncoding::Transit)?;
    if (200..300).contains(&status) {
        return Ok(answer);
    }
    Err(response::with_url(
        response::error_for_status(status, &answer),
        &url,
    ))
}
/// Sends one Transit-encoded body and returns status plus the undecoded
/// answer — the probe prints Penpot's rejection text verbatim.
pub fn send_raw_transit(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
) -> Result<(u16, Value), PenpotterError> {
    post(http, config, rpc, body, BodyEncoding::Transit)
}
