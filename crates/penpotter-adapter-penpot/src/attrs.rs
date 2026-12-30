//! The generic attribute write tool: one `mod-obj` `set` for an attribute the
//! caller names, verified by reading the file back.
//!
//! It is the escape hatch for attributes no dedicated tool covers. Attributes
//! that identify or structure the shape (`id`, `type`, `pageId`, `shapes`) are
//! refused — writing them would corrupt the object graph — and so are the two
//! attributes Penpot types as records (`selrect`, `points`), which only a
//! Transit-encoded body can carry (`penpot_set_shape_geometry`). Writing a
//! box attribute (`x`, `y`, `width`, `height`) leaves `selrect` and `points`
//! stale: use `penpot_set_shape_geometry` for geometry.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::place;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 1] = ["penpot_set_shape_attr"];

/// Attributes that identify, place or structure a shape in the file's object
/// graph: the identity keys, the page reference and the children list.
const RESERVED_ATTRS: [&str; 5] = ["id", "type", "pageId", "page-id", "shapes"];

/// Attributes Penpot validates as `Rect`/`Point` records.
const RECORD_ATTRS: [&str; 2] = ["selrect", "points"];

/// Whether `name` is one of this module's tools.
pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Runs the attribute tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_set_shape_attr" => set_shape_attr(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not an attribute tool"),
            false,
        )),
    }
}

/// Sets one attribute of one shape to a JSON value and verifies the stored
/// value by reading the file back.
fn set_shape_attr(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_attr", args)?;
    args.allow(&["fileId", "shapeId", "attr", "value"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let attr = args.required_string("attr")?;
    let value = args.required_value("value")?;
    if RESERVED_ATTRS.contains(&attr.as_str()) {
        return Err(args.invalid(&format!(
            "attribute {attr} identifies the shape and cannot be written here"
        )));
    }
    if RECORD_ATTRS.contains(&attr.as_str()) {
        return Err(args.invalid(&format!(
            "attribute {attr} needs a Transit-encoded record; use penpot_set_shape_geometry"
        )));
    }

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let Some(shape) = files::find_shape(&before, &shape_id)? else {
        return Err(args.invalid(&format!(
            "shape {shape_id} is not in file {}",
            revision.id
        )));
    };
    place::refuse_root_frame(&args, &shape)?;
    let edit = files::mod_obj_set(&shape.page_id, &shape_id, &attr, value.clone());
    let back = edit::apply(http, config, &file_id, &revision, &[edit])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "attr": attr,
        "value": value,
        "verified": stored
            .and_then(|object| object.get(attr.as_str()))
            .is_some_and(|current| values_equal(current, &value)),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// JSON equality with a float tolerance for numbers (a stored `1` and a sent
/// `1.0` are the same value).
fn values_equal(current: &Value, wanted: &Value) -> bool {
    match (current.as_f64(), wanted.as_f64()) {
        (Some(a), Some(b)) if current.is_number() && wanted.is_number() => (a - b).abs() < 1e-9,
        _ => current == wanted,
    }
}
