//! Structural shape tools: duplicating one leaf shape.
//!
//! Duplicating is one `add-obj` change: the stored object is copied with a
//! fresh id and the new name, everything else (geometry, fills, text content)
//! travels with the copy. A shape with children is refused — cloning a whole
//! subtree needs an add-obj ordering the change protocol does not document.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::{Args, NAME_MAX_CHARS};
use crate::change;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::geometry;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 1] = ["penpot_duplicate_shape"];

/// Whether `name` is one of this module's tools.
pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Runs one structure tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_duplicate_shape" => duplicate_shape(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a structure tool"),
            false,
        )),
    }
}

/// Copies one leaf shape (`add-obj` with a fresh id) and verifies the copy by
/// reading the file back.
fn duplicate_shape(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_duplicate_shape", args)?;
    args.allow(&["fileId", "shapeId", "name"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let wanted_name = args.optional_string("name")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let Some(shape) = files::find_shape(&before, &shape_id)? else {
        return Err(args.invalid(&format!(
            "shape {shape_id} is not in file {}",
            revision.id
        )));
    };
    let Some(object) = files::find_shape_object(&before, &shape_id)? else {
        return Err(args.invalid(&format!("shape {shape_id} has no object map")));
    };
    if geometry::has_children(object) {
        return Err(args.invalid(&format!(
            "shape {shape_id} is a {} with children; cloning a subtree is not supported",
            shape.kind
        )));
    }
    let name = match wanted_name {
        Some(name) => name,
        None => format!("{} copy", shape.name),
    };
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(args.invalid(&format!(
            "argument name must be at most {NAME_MAX_CHARS} characters"
        )));
    }

    let copy_id = files::new_uuid()?;
    let mut copy = object.clone();
    copy["id"] = json!(copy_id);
    copy["name"] = json!(name);
    let frame_id = copy
        .get("frameId")
        .and_then(Value::as_str)
        .or_else(|| copy.get("parentId").and_then(Value::as_str))
        .unwrap_or(files::NIL_FRAME_ID)
        .to_string();
    let add = files::add_obj(&copy_id, &shape.page_id, &frame_id, copy);
    let back = edit::apply(http, config, &file_id, &revision, &[add])?;

    let stored = files::find_shape_object(&back.file, &copy_id)?;
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": copy_id,
        "sourceShapeId": shape_id,
        "pageId": shape.page_id,
        "frameId": frame_id,
        "name": name,
        "verified": stored.is_some_and(|object| {
            object.get("name").and_then(Value::as_str) == Some(name.as_str())
        }),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}
