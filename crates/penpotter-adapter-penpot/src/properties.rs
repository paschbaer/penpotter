//! Shape property write tools: the fills and strokes arrays and the scalar
//! shape properties (opacity, hidden, locked, blendMode).
//!
//! Each call writes only what it names, all of it in one `mod-obj` change
//! (one `set` operation per attribute), and reports what the read-back shows.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Map, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::geometry;
use crate::json_eq;
use crate::place;
use crate::transit;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 3] = [
    "penpot_set_shape_fills",
    "penpot_set_shape_properties",
    "penpot_set_shape_rotation",
];

/// The blend modes Penpot accepts.
pub const BLEND_MODES: [&str; 16] = [
    "normal",
    "multiply",
    "screen",
    "overlay",
    "darken",
    "lighten",
    "color-dodge",
    "color-burn",
    "hard-light",
    "soft-light",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

/// Runs one property tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_set_shape_fills" => set_shape_fills(http, config, args),
        "penpot_set_shape_properties" => set_shape_properties(http, config, args),
        "penpot_set_shape_rotation" => set_shape_rotation(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a property tool"),
            false,
        )),
    }
}

/// One `set` operation of a `mod-obj` change.
fn set(attr: &str, val: Value) -> Value {
    json!({ "type": "set", "attr": attr, "val": val })
}

/// The stored form of a fill or stroke map. Penpot stores those maps in
/// camelCase (`fillColor`, `strokeOpacity`) and accepts their kebab-case
/// aliases on the way in (`fill-color`), converting them when it stores the
/// shape. Comparing both sides in the stored form keeps a write verified when
/// the caller passed an alias.
fn stored_form(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(stored_form).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| (camel_key(key), stored_form(item)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `fill-color` -> `fillColor`; a key without a dash is kept as it is.
fn camel_key(key: &str) -> String {
    let mut parts = key.split('-');
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let mut chars = part.chars();
        if let Some(head) = chars.next() {
            out.extend(head.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}

/// The stored shape reference of a file, or the invalid-arguments error.
fn stored_shape(
    args: &Args,
    file: &Value,
    file_id: &str,
    shape_id: &str,
) -> Result<files::ShapeRef, PenpotterError> {
    files::find_shape(file, shape_id)?
        .ok_or_else(|| args.invalid(&format!("shape {shape_id} is not in file {file_id}")))
}

/// Replaces the fills and/or strokes of one shape (one `mod-obj` change with
/// one `set` per named list) and verifies the stored lists by read-back.
fn set_shape_fills(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_fills", args)?;
    args.allow(&["fileId", "shapeId", "fills", "strokes"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let fills = args.optional_value_list("fills")?;
    let strokes = args.optional_value_list("strokes")?;
    if fills.is_none() && strokes.is_none() {
        return Err(args.invalid("at least one of fills and strokes is required"));
    }
    for (key, list) in [("fills", &fills), ("strokes", &strokes)] {
        if let Some(items) = list {
            if items.iter().any(|item| !item.is_object()) {
                return Err(args.invalid(&format!(
                    "argument {key} must be a list of objects (one map per entry)"
                )));
            }
            // The keyword-typed enum values (stroke-alignment, stroke-style,
            // stroke-cap-start/end, a gradient's type) are validated against
            // Penpot's own allowed sets before any request: an invalid value
            // is refused locally instead of as an upstream assertion.
            transit::validate_keyword_values(items)
                .map_err(|message| args.invalid(&format!("{key}: {message}")))?;
        }
    }

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = stored_shape(&args, &before, &revision.id, &shape_id)?;
    place::refuse_root_frame(&args, &before, &shape)?;
    let mut requested: Vec<(&str, &Vec<Value>)> = Vec::new();
    if let Some(items) = &fills {
        requested.push(("fills", items));
    }
    if let Some(items) = &strokes {
        requested.push(("strokes", items));
    }
    // A fill or stroke that names a keyword-typed enum (an alignment, style,
    // cap or a gradient's type) cannot travel in a JSON body: Penpot types
    // the value as a keyword (`:inner`), so the change goes out as Transit.
    let needs_transit = requested
        .iter()
        .any(|(_, items)| transit::needs_keyword_values(items));
    let back = if needs_transit {
        let attributes: Vec<(&str, Value)> = requested
            .iter()
            .map(|(attr, items)| (*attr, json!(items)))
            .collect();
        let change = transit::mod_obj_set_change(&shape.page_id, &shape_id, &attributes);
        edit::apply_transit(http, config, &file_id, &revision, &[change])?
    } else {
        let operations: Vec<Value> = requested
            .iter()
            .map(|(attr, items)| set(attr, json!(items)))
            .collect();
        let change = geometry::mod_obj_set_many(&shape.page_id, &shape_id, operations);
        edit::apply(http, config, &file_id, &revision, &[change])?
    };

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let verified = stored.is_some_and(|object| {
        requested.iter().all(|(attr, items)| {
            object.get(*attr).is_some_and(|value| {
                json_eq::json_equal(
                    &stored_form(value),
                    &stored_form(&Value::Array((*items).clone())),
                )
            })
        })
    });
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "fills": fills,
        "strokes": strokes,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Writes opacity, hidden, locked and/or blendMode of one shape (one `mod-obj`
/// change with one `set` per named property) and verifies them by read-back.
fn set_shape_properties(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_properties", args)?;
    args.allow(&["fileId", "shapeId", "opacity", "hidden", "locked", "blendMode"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let opacity = args.optional_number("opacity")?;
    if let Some(value) = opacity {
        if !(0.0..=1.0).contains(&value) {
            return Err(args.invalid("opacity must be between 0 and 1"));
        }
    }
    let hidden = args.optional_bool("hidden")?;
    let locked = args.optional_bool("locked")?;
    let blend_mode = args.optional_string("blendMode")?;
    if let Some(mode) = &blend_mode {
        if !BLEND_MODES.contains(&mode.as_str()) {
            return Err(args.invalid(&format!(
                "blendMode {mode} is unknown; allowed: {}",
                BLEND_MODES.join(", ")
            )));
        }
    }

    let mut operations = Vec::new();
    let mut properties = Map::new();
    if let Some(value) = opacity {
        operations.push(set("opacity", json!(value)));
        properties.insert("opacity".to_string(), json!(value));
    }
    if let Some(value) = hidden {
        operations.push(set("hidden", json!(value)));
        properties.insert("hidden".to_string(), json!(value));
    }
    if let Some(value) = locked {
        operations.push(set("locked", json!(value)));
        properties.insert("locked".to_string(), json!(value));
    }
    if let Some(value) = &blend_mode {
        operations.push(set("blendMode", json!(value)));
        properties.insert("blendMode".to_string(), json!(value));
    }
    if operations.is_empty() {
        return Err(args.invalid(
            "at least one of opacity, hidden, locked and blendMode is required",
        ));
    }

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = stored_shape(&args, &before, &revision.id, &shape_id)?;
    place::refuse_root_frame(&args, &before, &shape)?;
    let change = geometry::mod_obj_set_many(&shape.page_id, &shape_id, operations);
    let back = edit::apply(http, config, &file_id, &revision, &[change])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let verified = stored.is_some_and(|object| {
        properties.iter().all(|(key, value)| {
            object
                .get(key)
                .is_some_and(|current| json_eq::json_equal(current, value))
        })
    });
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "properties": Value::Object(properties),
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Writes the rotation of one shape in degrees together with the geometry
/// Penpot stores for it (the `rotation` normalized to `[0, 360)`, the
/// relative rotation matrix and its inverse, the rotated corners and the
/// shape's own box as `selrect`) in one Transit change, and verifies the
/// stored shape by reading the file back. A shape with children is refused:
/// its children would keep stale geometry.
fn set_shape_rotation(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_rotation", args)?;
    args.allow(&["fileId", "shapeId", "rotation"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let degrees = args.required_number("rotation")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = stored_shape(&args, &before, &revision.id, &shape_id)?;
    place::refuse_root_frame(&args, &before, &shape)?;
    let Some(object) = files::find_shape_object(&before, &shape_id)? else {
        return Err(args.invalid(&format!("shape {shape_id} has no object map")));
    };
    if geometry::has_children(object) {
        return Err(args.invalid(&format!(
            "shape {shape_id} is a {} with children; only a leaf shape can be rotated (its children would keep stale geometry)",
            shape.kind
        )));
    }
    let Some(rect) = geometry::shape_box(object) else {
        return Err(args.invalid(&format!(
            "shape {shape_id} carries no numeric box to rotate about"
        )));
    };
    let change = geometry::rotation_change(&shape.page_id, &shape_id, rect, degrees);
    let back = edit::apply_transit(http, config, &file_id, &revision, &[change])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let verified = stored.is_some_and(|object| geometry::rotation_matches(object, rect, degrees));
    let matrix = geometry::rotation_matrix(degrees);
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "rotation": geometry::normalized_rotation(degrees),
        "transform": {
            "a": matrix[0], "b": matrix[1], "c": matrix[2],
            "d": matrix[3], "e": matrix[4], "f": matrix[5],
        },
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}
