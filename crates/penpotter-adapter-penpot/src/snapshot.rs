//! File history as a tool: restoring one saved version of a file.
//!
//! `restore-file-snapshot` was proven live through the spike (`history`); this
//! tool puts the same call on the MCP surface with the read-back every write
//! tool reports: the revision, the page count and the shape count before and
//! after the restore.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::files;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 1] = ["penpot_restore_snapshot"];

/// The RPC of the restore, as learned with `probe_history_rpcs`.
pub const RESTORE_RPC: &str = "restore-file-snapshot";

/// Whether `name` is one of this module's tools.
pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Runs the snapshot tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_restore_snapshot" => restore_snapshot(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a snapshot tool"),
            false,
        )),
    }
}

/// Restores one saved version: read the file, send `restore-file-snapshot`,
/// read the file back. The read-back reports the revision, page and shape
/// counts before and after and whether the revision moved forward.
fn restore_snapshot(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_restore_snapshot", args)?;
    args.allow(&["fileId", "snapshotId"])?;
    let file_id = args.required_string("fileId")?;
    let snapshot_id = args.required_string("snapshotId")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let pages_before = files::pages(&before)?.len();
    let shapes_before = files::list_shapes(&before)?.len();

    change::send(
        http,
        config,
        RESTORE_RPC,
        json!({ "file-id": file_id, "id": snapshot_id }),
    )?;

    let after = change::get_file(http, config, &file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let pages_after = files::pages(&after)?.len();
    let shapes_after = files::list_shapes(&after)?.len();
    Ok(json!({
        "fileId": after_revision.id,
        "snapshotId": snapshot_id,
        "revnBefore": revision.revn,
        "revnAfter": after_revision.revn,
        "pagesBefore": pages_before,
        "pagesAfter": pages_after,
        "shapesBefore": shapes_before,
        "shapesAfter": shapes_after,
        "verified": after_revision.revn > revision.revn,
    }))
}
