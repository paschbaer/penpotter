//! Penpot file model subset and the `update-file` change protocol.
//!
//! The REST API edits files through changes (event sourcing): `get-file`
//! answers the file with its `revn`/`vern`, and `update-file` applies a vector
//! of changes against exactly that revision. This module is the pure mapping
//! half: reading the revision envelope, selecting an editable shape and
//! building the change bodies. No I/O happens here.
//!
//! Schema provenance (penpot/penpot): `backend/src/app/rpc/commands/files_update.clj`
//! (`update-file` params), `common/src/app/common/files/changes.cljc`
//! (`schema:change`, `mod-obj`), `docs/technical-guide/developer/abstraction-levels.md`
//! (idempotence + minimal scope rules).

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Map, Value};

/// Revision envelope of a Penpot file (`get-file` answer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRevision {
    pub id: String,
    pub revn: u64,
    pub vern: u64,
}

/// One page of the file, with its object count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSummary {
    pub id: String,
    pub name: String,
    pub objects: usize,
}

/// A shape a change can address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeRef {
    pub id: String,
    pub page_id: String,
    pub kind: String,
    pub name: String,
}

fn protocol(message: impl Into<String>) -> PenpotterError {
    PenpotterError::new(ErrorCode::UpstreamProtocol, message, false)
}

/// Reads `id`, `revn` and `vern` from a `get-file` answer.
pub fn parse_revision(file: &Value) -> Result<FileRevision, PenpotterError> {
    let id = file
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| protocol("file answer has no string `id`"))?;
    let revn = file
        .get("revn")
        .and_then(Value::as_u64)
        .ok_or_else(|| protocol("file answer has no numeric `revn`"))?;
    let vern = file
        .get("vern")
        .and_then(Value::as_u64)
        .ok_or_else(|| protocol("file answer has no numeric `vern`"))?;
    Ok(FileRevision {
        id: id.to_string(),
        revn,
        vern,
    })
}

/// The `data.pages-index` object of a `get-file` answer.
pub fn pages_index(file: &Value) -> Result<&Map<String, Value>, PenpotterError> {
    file.pointer("/data/pages-index")
        .and_then(Value::as_object)
        .ok_or_else(|| protocol("file answer has no `data.pages-index` object"))
}

/// Page id, name and object count for every page, in file order.
pub fn pages(file: &Value) -> Result<Vec<PageSummary>, PenpotterError> {
    let index = pages_index(file)?;
    let mut out = Vec::with_capacity(index.len());
    for (id, page) in index {
        let name = page
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let objects = page
            .get("objects")
            .and_then(Value::as_object)
            .map_or(0, Map::len);
        out.push(PageSummary {
            id: id.clone(),
            name,
            objects,
        });
    }
    Ok(out)
}

fn objects_of(page: &Value) -> Option<&Map<String, Value>> {
    page.get("objects").and_then(Value::as_object)
}

fn shape_ref(page_id: &str, id: &str, shape: &Value) -> ShapeRef {
    ShapeRef {
        id: id.to_string(),
        page_id: page_id.to_string(),
        kind: shape
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string(),
        name: shape
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    }
}

/// Picks a shape a change can address: the first leaf shape (anything but the
/// page's root frame and any other frame) in file order, falling back to the
/// first non-root object. `None` for an empty file.
pub fn select_shape(file: &Value) -> Result<Option<ShapeRef>, PenpotterError> {
    let index = pages_index(file)?;
    let mut fallback: Option<ShapeRef> = None;
    for (page_id, page) in index {
        let Some(objects) = objects_of(page) else {
            continue;
        };
        for (id, shape) in objects {
            // The page's root frame carries the page id; never touch it.
            if id == page_id {
                continue;
            }
            let candidate = shape_ref(page_id, id, shape);
            if candidate.kind != "frame" {
                return Ok(Some(candidate));
            }
            if fallback.is_none() {
                fallback = Some(candidate);
            }
        }
    }
    Ok(fallback)
}

/// Looks up one shape by id across all pages.
pub fn find_shape(file: &Value, shape_id: &str) -> Option<ShapeRef> {
    let index = pages_index(file).ok()?;
    for (page_id, page) in index {
        let objects = objects_of(page)?;
        if let Some(shape) = objects.get(shape_id) {
            return Some(shape_ref(page_id, shape_id, shape));
        }
    }
    None
}

/// A `mod-obj` change: one `set` operation on one attribute of one shape.
/// Idempotent by construction (set a value, never increment), minimal in scope
/// (a single attribute).
pub fn mod_obj_set(page_id: &str, shape_id: &str, attr: &str, val: Value) -> Value {
    json!({
        "type": "mod-obj",
        "id": shape_id,
        "page-id": page_id,
        "operations": [{ "type": "set", "attr": attr, "val": val }],
    })
}

/// The `update-file` request body for a set of changes against a revision.
pub fn update_file_body(
    file_id: &str,
    session_id: &str,
    revn: u64,
    vern: u64,
    changes: &[Value],
) -> Value {
    json!({
        "id": file_id,
        "session-id": session_id,
        "revn": revn,
        "vern": vern,
        "changes": changes,
    })
}

/// Mints a random session id (UUID v4, lowercase hyphenated) for `update-file`.
pub fn new_session_id() -> Result<String, PenpotterError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|e| PenpotterError::new(ErrorCode::Internal, format!("entropy: {e}"), false))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}
