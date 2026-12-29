//! Semantic shape tools: compact reads and verified writes on top of the
//! change protocol (`get-file` → `update-file`).
//!
//! A design file carries thousands of shapes, so no tool returns the raw
//! `get-file` answer: each one projects a bounded result. A write sends one
//! `update-file` change against the revision just read and then reads the file
//! back to report whether the change is visible.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::detail::{self, ShapeDetail};
use crate::files::{self, ShapeRef};
use crate::objects::{rect_object, RectBox};
use crate::geometry;
use crate::transport::PenpotHttp;

/// Every semantic tool name, in catalog order.
pub const TOOL_NAMES: [&str; 6] = [
    "penpot_list_shapes",
    "penpot_get_shape",
    "penpot_rename_shape",
    "penpot_create_rect",
    "penpot_set_shape_geometry",
    "penpot_delete_shape",
];

/// Default and maximum number of shapes `penpot_list_shapes` answers.
pub const DEFAULT_LIMIT: usize = 50;
pub const MAX_LIMIT: usize = 200;

/// Whether `name` is one of the semantic shape tools.
pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Runs one semantic tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_list_shapes" => list_shapes(http, config, args),
        "penpot_get_shape" => get_shape(http, config, args),
        "penpot_rename_shape" => rename_shape(http, config, args),
        "penpot_create_rect" => create_rect(http, config, args),
        "penpot_set_shape_geometry" => set_shape_geometry(http, config, args),
        "penpot_delete_shape" => delete_shape(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a shape tool"),
            false,
        )),
    }
}

/// The shapes of one file, filtered by page, type and name and bounded by
/// `limit`; the page list travels along so the caller can pick a `pageId`.
fn list_shapes(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_list_shapes", args)?;
    args.allow(&["fileId", "pageId", "type", "nameContains", "limit"])?;
    let file_id = args.required_string("fileId")?;
    let page_id = args.optional_string("pageId")?;
    let kind = args.optional_string("type")?;
    let needle = args
        .optional_string("nameContains")?
        .map(|text| text.to_lowercase());
    let limit = args.optional_limit("limit", DEFAULT_LIMIT, MAX_LIMIT)?;

    let file = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&file)?;
    let pages = files::pages(&file)?;
    let shapes = files::list_shapes(&file)?;
    let matched: Vec<&ShapeRef> = shapes
        .iter()
        .filter(|shape| {
            page_id
                .as_deref()
                .is_none_or(|wanted| wanted == shape.page_id)
                && kind.as_deref().is_none_or(|wanted| wanted == shape.kind)
                && needle
                    .as_deref()
                    .is_none_or(|text| shape.name.to_lowercase().contains(text))
        })
        .collect();
    let returned: Vec<Value> = matched
        .iter()
        .take(limit)
        .map(|shape| {
            json!({
                "id": shape.id,
                "type": shape.kind,
                "name": shape.name,
                "pageId": shape.page_id,
            })
        })
        .collect();
    let page_list: Vec<Value> = pages
        .iter()
        .map(|page| {
            json!({
                "id": page.id,
                "name": page.name,
                "shapes": page.objects,
            })
        })
        .collect();
    Ok(json!({
        "fileId": revision.id,
        "revn": revision.revn,
        "pages": page_list,
        "totalShapes": shapes.len(),
        "matched": matched.len(),
        "returned": returned.len(),
        "truncated": matched.len() > returned.len(),
        "shapes": returned,
    }))
}

/// One shape of a file as a compact projection.
fn get_shape(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_get_shape", args)?;
    args.allow(&["fileId", "shapeId", "include"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let wants = include_detail(&args)?;

    let file = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&file)?;
    let page_id = files::find_shape(&file, &shape_id)?
        .map(|shape| shape.page_id)
        .ok_or_else(|| not_found("penpot_get_shape", &shape_id, &revision.id))?;
    let shape = files::find_shape_object(&file, &shape_id)?
        .ok_or_else(|| not_found("penpot_get_shape", &shape_id, &revision.id))?;
    let mut projected = projection(shape, &page_id);
    if let Some(map) = projected.as_object_mut() {
        for (key, value) in detail::detail_fields(shape, &wants) {
            map.insert(key, value);
        }
    }
    Ok(json!({
        "fileId": revision.id,
        "revn": revision.revn,
        "shape": projected,
    }))
}

/// The detail an `include` selector asks for; an absent selector stays the
/// compact projection and an unknown name is an invalid argument (rejected
/// before the file is read).
fn include_detail(args: &Args) -> Result<Vec<ShapeDetail>, PenpotterError> {
    match args.optional_string_list("include")? {
        Some(values) => detail::parse_include(&values).map_err(|message| args.invalid(&message)),
        None => Ok(Vec::new()),
    }
}

/// Identity, placement and box of a shape — never the whole object, so fills,
/// strokes and text content stay in the file unless the caller names them in
/// `include` (see [`crate::detail`]).
fn projection(shape: &Value, page_id: &str) -> Value {
    json!({
        "id": shape.get("id"),
        "type": shape.get("type"),
        "name": shape.get("name"),
        "pageId": page_id,
        "parentId": shape.get("parentId"),
        "frameId": shape.get("frameId"),
        "x": shape.get("x"),
        "y": shape.get("y"),
        "width": shape.get("width"),
        "height": shape.get("height"),
        "rotation": shape.get("rotation"),
        "selrect": shape.get("selrect"),
    })
}

/// Renames one shape (`mod-obj` set `name`) and reports whether the read-back
/// shows the new name.
fn rename_shape(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_rename_shape", args)?;
    args.allow(&["fileId", "shapeId", "name"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let name = args.required_name()?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = files::find_shape(&before, &shape_id)?
        .ok_or_else(|| not_found("penpot_rename_shape", &shape_id, &revision.id))?;
    let edit = files::mod_obj_set(&shape.page_id, &shape.id, "name", json!(name.clone()));
    let session_id = files::new_session_id()?;
    change::update_file(http, config, &file_id, &session_id, &revision, &[edit])?;

    let after = change::get_file(http, config, &file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let observed = files::find_shape(&after, &shape_id)?.map(|shape| shape.name);
    let verified = observed.as_deref() == Some(name.as_str());
    Ok(json!({
        "fileId": after_revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "name": name,
        "observedName": observed,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": after_revision.revn,
    }))
}

/// Creates one rectangle (`add-obj`) in the given page and frame (default: the
/// first page and its root frame) and reports whether the read-back shows it.
fn create_rect(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_create_rect", args)?;
    args.allow(&[
        "fileId", "pageId", "frameId", "name", "x", "y", "width", "height",
    ])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;
    let rect = RectBox {
        x: args.required_number("x")?,
        y: args.required_number("y")?,
        width: args.required_number("width")?,
        height: args.required_number("height")?,
    };
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Err(args.invalid("width and height must be greater than zero"));
    }
    let page_wanted = args.optional_string("pageId")?;
    let frame_wanted = args.optional_string("frameId")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let Some((page_id, root_frame)) = files::page_with_root(&before, page_wanted.as_deref())? else {
        return Err(args.invalid(&format!(
            "page {} is not in file {}",
            page_wanted.as_deref().unwrap_or("<first>"),
            revision.id
        )));
    };
    let frame_id = match frame_wanted {
        Some(wanted) => {
            let Some(frame) = files::find_shape(&before, &wanted)? else {
                return Err(args.invalid(&format!(
                    "frame {wanted} is not in file {}",
                    revision.id
                )));
            };
            if frame.kind != "frame" {
                return Err(args.invalid(&format!("shape {wanted} is not a frame")));
            }
            // A frame of another page would make an inconsistent add-obj.
            if frame.page_id != page_id {
                return Err(args.invalid(&format!(
                    "frame {wanted} is not on page {page_id}"
                )));
            }
            wanted
        }
        None => root_frame,
    };

    let shape_id = files::new_uuid()?;
    let obj = rect_object(&shape_id, &page_id, &frame_id, &name, rect);
    let add = files::add_obj(&shape_id, &page_id, &frame_id, obj);
    let session_id = files::new_session_id()?;
    change::update_file(http, config, &file_id, &session_id, &revision, &[add])?;

    let after = change::get_file(http, config, &file_id)?;
    let after_revision = files::parse_revision(&after)?;
    Ok(json!({
        "fileId": after_revision.id,
        "shapeId": shape_id,
        "pageId": page_id,
        "frameId": frame_id,
        "name": name,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "verified": files::find_shape_object(&after, &shape_id)?.is_some(),
        "revnBefore": revision.revn,
        "revnAfter": after_revision.revn,
    }))
}

/// Moves or resizes one unrotated leaf shape: one Transit-encoded `mod-obj`
/// change writes the box, the `Rect` record and the four `Point` records (a
/// plain JSON body cannot carry those two), and the read-back reports whether
/// the stored geometry matches the requested box.
fn set_shape_geometry(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_geometry", args)?;
    args.allow(&["fileId", "shapeId", "x", "y", "width", "height"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let page_id = files::find_shape(&before, &shape_id)?
        .map(|shape| shape.page_id)
        .ok_or_else(|| not_found("penpot_set_shape_geometry", &shape_id, &revision.id))?;
    let shape = files::find_shape_object(&before, &shape_id)?
        .ok_or_else(|| not_found("penpot_set_shape_geometry", &shape_id, &revision.id))?;
    let Some(stored) = geometry::shape_box(shape) else {
        return Err(args.invalid(&format!("shape {shape_id} carries no numeric box")));
    };
    let rect = RectBox {
        x: args.optional_number("x")?.unwrap_or(stored.x),
        y: args.optional_number("y")?.unwrap_or(stored.y),
        width: args.optional_number("width")?.unwrap_or(stored.width),
        height: args.optional_number("height")?.unwrap_or(stored.height),
    };
    if rect == stored {
        return Err(args.invalid(
            "no geometry change: x, y, width and height match the stored box",
        ));
    }
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Err(args.invalid("width and height must be greater than zero"));
    }
    if geometry::rotation_of(shape).unwrap_or(0.0) != 0.0 {
        return Err(args.invalid(&format!(
            "shape {shape_id} is rotated: only rotation 0 is supported"
        )));
    }
    if geometry::has_children(shape) {
        return Err(args.invalid(&format!(
            "shape {shape_id} has children: only leaf shapes are supported"
        )));
    }

    let edit = geometry::transit_geometry_change(&page_id, &shape_id, rect);
    let session_id = files::new_session_id()?;
    change::update_file_transit(http, config, &file_id, &session_id, &revision, &[edit])?;

    let after = change::get_file(http, config, &file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let verified = files::find_shape_object(&after, &shape_id)?
        .is_some_and(|stored| geometry::geometry_matches(stored, rect));
    Ok(json!({
        "fileId": after_revision.id,
        "shapeId": shape_id,
        "pageId": page_id,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": after_revision.revn,
    }))
}

/// Deletes one shape (`del-obj`) and verifies the removal by reading the file
/// back. Penpot removes the shape together with all its descendants and
/// unlinks it from its parent (`delete-shape`), so a container goes with one
/// change too — but only when the caller passes `recursive: true`. The page's
/// root frame (and the page id itself) can never be deleted.
fn delete_shape(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_delete_shape", args)?;
    args.allow(&["fileId", "shapeId", "pageId", "recursive"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let page_wanted = args.optional_string("pageId")?;
    let recursive = args.optional_bool("recursive")?.unwrap_or(false);

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = files::find_shape(&before, &shape_id)?
        .ok_or_else(|| not_found("penpot_delete_shape", &shape_id, &revision.id))?;
    if let Some(wanted) = page_wanted.as_deref() {
        if wanted != shape.page_id {
            return Err(args.invalid(&format!(
                "shape {shape_id} is not on page {wanted}"
            )));
        }
    }
    let Some(page) = files::find_page(&before, &shape.page_id)? else {
        return Err(args.invalid(&format!(
            "page {} is not in file {}",
            shape.page_id, revision.id
        )));
    };
    if shape_id == shape.page_id || shape_id == files::NIL_FRAME_ID {
        return Err(args.invalid(&format!(
            "shape {shape_id} is the root frame of page {} and cannot be deleted",
            shape.page_id
        )));
    }
    let descendants = files::descendant_ids(page, &shape_id);
    if (!descendants.is_empty() || is_container_kind(&shape.kind)) && !recursive {
        return Err(args.invalid(&format!(
            "shape {shape_id} is a {} with {} descendants; pass recursive: true to delete it",
            shape.kind,
            descendants.len()
        )));
    }

    let session_id = files::new_session_id()?;
    let change = files::del_obj(&shape.page_id, &shape_id);
    change::update_file(http, config, &file_id, &session_id, &revision, &[change])?;

    let after = change::get_file(http, config, &file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let mut remaining = 0usize;
    if files::find_shape(&after, &shape_id)?.is_some() {
        remaining += 1;
    }
    for id in &descendants {
        if files::find_shape(&after, id)?.is_some() {
            remaining += 1;
        }
    }
    Ok(json!({
        "fileId": after_revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "previousName": shape.name,
        "kind": shape.kind,
        "deletedShapes": (1 + descendants.len()) - remaining,
        "remaining": remaining,
        "verified": remaining == 0,
        "revnBefore": revision.revn,
        "revnAfter": after_revision.revn,
    }))
}

/// Shape kinds that hold children in Penpot (`container?`): a container is
/// deleted only with the explicit `recursive` opt-in, even when its `shapes`
/// list is empty.
fn is_container_kind(kind: &str) -> bool {
    matches!(kind, "frame" | "group" | "bool")
}

/// The invalid-arguments error of a shape id that the file does not contain.
fn not_found(tool: &str, shape_id: &str, file_id: &str) -> PenpotterError {
    PenpotterError::new(
        ErrorCode::InvalidArguments,
        format!("{tool}: shape {shape_id} is not in file {file_id}"),
        false,
    )
}
