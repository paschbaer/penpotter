//! The `update-file` change builders of the Penpot change protocol: pure data
//! maps the write tools send, no I/O.
//!
//! Schema provenance (penpot/penpot): `common/src/app/common/files/changes.cljc`
//! (`add-obj`, `mod-obj`, `del-obj`, the page changes). A change addresses a
//! page and names kebab-case keys.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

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

/// An `add-obj` change: create one object on a page inside a frame. Penpot
/// sets the stored `parentId`/`frameId` from the change fields (`parent-id`
/// defaults to `frame-id`) and registers the new id in the parent's `shapes`
/// list; the object map carries the complete new shape, including its own
/// `id`.
pub fn add_obj(id: &str, page_id: &str, frame_id: &str, obj: Value) -> Value {
    add_obj_change(id, page_id, frame_id, None, obj)
}

/// An `add-obj` change whose new object goes into `parent_id` (a frame or a
/// group) inside `frame_id`: Penpot stores `parent-id`/`frame-id` and appends
/// the id to `parent_id`'s `shapes` list. The parent must exist when the
/// change is applied (a change vector is applied in order, so a parent added
/// earlier in the same vector works).
pub fn add_obj_in_parent(
    id: &str,
    page_id: &str,
    frame_id: &str,
    parent_id: &str,
    obj: Value,
) -> Value {
    add_obj_change(id, page_id, frame_id, Some(parent_id), obj)
}

/// The shared `add-obj` map: `parent-id` is written only when the caller names
/// a parent other than the frame.
fn add_obj_change(
    id: &str,
    page_id: &str,
    frame_id: &str,
    parent_id: Option<&str>,
    obj: Value,
) -> Value {
    let mut change = json!({
        "type": "add-obj",
        "id": id,
        "page-id": page_id,
        "frame-id": frame_id,
        "obj": obj,
    });
    if let Some(parent_id) = parent_id {
        change["parent-id"] = json!(parent_id);
    }
    change
}

/// A `del-obj` change: remove one object from a page.
pub fn del_obj(page_id: &str, shape_id: &str) -> Value {
    json!({
        "type": "del-obj",
        "id": shape_id,
        "page-id": page_id,
    })
}

/// An `add-page` change: create one empty page under its own id.
pub fn add_page(page_id: &str, name: &str) -> Value {
    json!({
        "type": "add-page",
        "id": page_id,
        "name": name,
    })
}

/// A `mod-page` change: rename one page.
pub fn mod_page(page_id: &str, name: &str) -> Value {
    json!({
        "type": "mod-page",
        "id": page_id,
        "name": name,
    })
}

/// A `del-page` change: remove one page together with everything it holds.
pub fn del_page(page_id: &str) -> Value {
    json!({
        "type": "del-page",
        "id": page_id,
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

/// Mints a random identifier (UUID v4, lowercase hyphenated).
pub fn new_uuid() -> Result<String, PenpotterError> {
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

/// Mints a random session id for `update-file` (a session id is a UUID v4).
pub fn new_session_id() -> Result<String, PenpotterError> {
    new_uuid()
}
