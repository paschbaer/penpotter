//! Penpot file-history (snapshot) RPCs: listing the saved versions of a file,
//! reading one of them and restoring a file to it. The RPC names were learned
//! with `probe_history_rpcs`; `restore-file-snapshot` is the server-side way to
//! roll a file back to a saved version without the browser UI.

use serde_json::{json, Value};

use penpotter_core::PenpotterError;

use crate::change::{get_file, send_raw};
use crate::config::PenpotConfig;
use crate::files;
use crate::transport::PenpotHttp;

/// Candidate RPC names of Penpot's file-history (snapshot) area. Sent with an
/// empty body: a known command answers with its parameter validation, an
/// unknown one with a not-found. No call can touch a file.
const HISTORY_RPCS: &[&str] = &[
    "get-file-snapshots",
    "get-file-snapshot",
    "update-file-snapshot",
    "create-file-snapshot",
    "delete-file-snapshot",
    "lock-file-snapshot",
    "unlock-file-snapshot",
    "restore-file-snapshot",
    "restore-file-version",
    "restore-file",
    "get-file-versions",
    "get-file-version",
    "get-file-history",
    "get-file-changes",
    "get-file-revisions",
];

/// Sends an empty body to candidate history RPC names and prints status plus
/// the first 160 characters of the answer, so the instance tells which of
/// them exist.
pub fn probe_history_rpcs(http: &dyn PenpotHttp, config: &PenpotConfig) -> String {
    let mut lines = Vec::new();
    for rpc in HISTORY_RPCS {
        match send_raw(http, config, rpc, json!({})) {
            Ok((status, body)) => {
                let text: String = body.to_string().chars().take(160).collect();
                lines.push(format!("{rpc} -> HTTP {status} {text}"));
            }
            Err(error) => lines.push(format!("{rpc} -> {error}")),
        }
    }
    lines.join("\n")
}

/// Reads one saved version (`get-file-snapshot`, read-only) and summarizes it
/// like the file read: revision, pages and shape count.
pub fn inspect_snapshot(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    snapshot_id: &str,
) -> Result<String, PenpotterError> {
    let file = crate::change::send(
        http,
        config,
        "get-file-snapshot",
        json!({ "file-id": file_id, "id": snapshot_id }),
    )?;
    let revision = files::parse_revision(&file)?;
    let pages = files::pages(&file)?;
    let shapes = files::list_shapes(&file)?;
    let mut lines = vec![format!(
        "snapshot {snapshot_id} of file {} revn={} vern={} pages={} shapes={}",
        revision.id,
        revision.revn,
        revision.vern,
        pages.len(),
        shapes.len()
    )];
    for page in &pages {
        lines.push(format!(
            "  page {} name={:?} objects={}",
            page.id, page.name, page.objects
        ));
    }
    Ok(lines.join("\n"))
}

/// Restores a saved version (`restore-file-snapshot`), prints the answer and
/// reads the file back so the effect is visible.
pub fn restore_snapshot(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    snapshot_id: &str,
) -> Result<String, PenpotterError> {
    let mut lines = Vec::new();
    let before = get_file(http, config, file_id)?;
    let before_revision = files::parse_revision(&before)?;
    lines.push(format!(
        "file {} before: revn={} vern={} pages={} shapes={}",
        before_revision.id,
        before_revision.revn,
        before_revision.vern,
        files::pages(&before)?.len(),
        files::list_shapes(&before)?.len()
    ));
    let (status, answer) = send_raw(
        http,
        config,
        "restore-file-snapshot",
        json!({ "file-id": file_id, "id": snapshot_id }),
    )?;
    let text = answer.to_string();
    let shown: String = text.chars().take(300).collect();
    lines.push(format!(
        "restore-file-snapshot {snapshot_id} -> HTTP {status} {shown}"
    ));
    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let pages = files::pages(&after)?;
    let shapes = files::list_shapes(&after)?;
    lines.push(format!(
        "file after: revn={} vern={} pages={} shapes={}",
        after_revision.revn,
        after_revision.vern,
        pages.len(),
        shapes.len()
    ));
    for page in &pages {
        lines.push(format!(
            "  page {} name={:?} objects={}",
            page.id, page.name, page.objects
        ));
    }
    Ok(lines.join("\n"))
}

/// Sends one RPC body and prints status plus a truncated answer, so a
/// snapshot call reveals its shape without guessing.
fn history_call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    rpc: &str,
    body: Value,
) -> Result<String, PenpotterError> {
    let (status, answer) = send_raw(http, config, rpc, body)?;
    let text = answer.to_string();
    let shown: String = text.chars().take(1500).collect();
    Ok(format!("{rpc} -> HTTP {status} {shown}"))
}

/// Lists the saved versions of a file (`get-file-snapshots`, read-only).
pub fn list_snapshots(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    history_call(
        http,
        config,
        "get-file-snapshots",
        json!({ "file-id": file_id }),
    )
}

/// Sends a `restore-file-snapshot` body carrying only the file id: Penpot's
/// validation error names the next required parameter (nothing is restored).
pub fn restore_snapshot_params(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    history_call(
        http,
        config,
        "restore-file-snapshot",
        json!({ "file-id": file_id }),
    )
}
