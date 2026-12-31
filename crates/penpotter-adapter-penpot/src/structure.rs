//! Structural shape tools: duplicating a shape subtree, moving a shape to
//! another parent (and to a position in that parent's child list).
//!
//! Duplicating is one `update-file` call of `add-obj` changes, parents before
//! their children: every copy gets a fresh id, the new name goes on the root
//! copy, and each `add-obj` carries the copy's final `parent-id`/`frame-id`
//! and `shapes` list, so the nesting is complete in the same call. Moving is
//! one Transit-encoded `mov-objects` change.

use std::collections::HashMap;

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::{Args, NAME_MAX_CHARS};
use crate::change;
use crate::changes;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::place;
use crate::transit;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 2] = ["penpot_duplicate_shape", "penpot_move_shape"];

/// Runs one structure tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_duplicate_shape" => duplicate_shape(http, config, args),
        "penpot_move_shape" => move_shape(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a structure tool"),
            false,
        )),
    }
}

/// Copies one shape subtree and verifies the copies by reading the file back.
///
/// The copies travel parents-first in ONE `update-file` call: every `add-obj`
/// carries the copy's final `parent-id` and `frame-id` plus its final `shapes`
/// list. Penpot stores the parent from those change fields and registers each
/// copy in that parent's `shapes` list — a parent added earlier in the same
/// call exists already — so no second nesting call is needed (proved live
/// 2026-12-31 on a frame, a group and a leaf inside a group).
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
    if files::find_shape_object(&before, &shape_id)?.is_none() {
        return Err(args.invalid(&format!("shape {shape_id} has no object map")));
    }
    place::refuse_root_frame(&args, &before, &shape)?;
    let name = match wanted_name {
        Some(name) => name,
        None => format!("{} copy", shape.name),
    };
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(args.invalid(&format!(
            "argument name must be at most {NAME_MAX_CHARS} characters"
        )));
    }

    let subtree = subtree_ids(&before, &shape);
    let copies = clone_subtree(&file_id, &shape_id, &name, &subtree, &before)?;
    let copy_id = copies[0].0.clone();
    let frame_id = copies[0]
        .1
        .get("frameId")
        .and_then(Value::as_str)
        .or_else(|| copies[0].1.get("parentId").and_then(Value::as_str))
        .unwrap_or(files::NIL_FRAME_ID)
        .to_string();
    let adds: Vec<Value> = copies
        .iter()
        .map(|(id, object)| {
            let parent = object
                .get("parentId")
                .and_then(Value::as_str)
                .unwrap_or(frame_id.as_str());
            let frame = object
                .get("frameId")
                .and_then(Value::as_str)
                .unwrap_or(frame_id.as_str());
            changes::add_obj_in_parent(id, &shape.page_id, frame, parent, object.clone())
        })
        .collect();
    let back = edit::apply(http, config, &file_id, &revision, &adds)?;

    let mut missing = 0usize;
    for (id, expected) in &copies {
        let Some(stored) = files::find_shape_object(&back.file, id)? else {
            missing += 1;
            continue;
        };
        let wanted_parent = expected.get("parentId").and_then(Value::as_str);
        if stored.get("parentId").and_then(Value::as_str) != wanted_parent {
            missing += 1;
            continue;
        }
        // The copy has to be reachable: its parent lists it in `shapes`.
        let listed = match wanted_parent {
            Some(parent) => files::find_shape_object(&back.file, parent)?
                .is_some_and(|parent| child_ids(parent).iter().any(|child| child == id)),
            None => false,
        };
        if !listed {
            missing += 1;
        }
    }
    let stored = files::find_shape_object(&back.file, &copy_id)?;
    let verified = stored.is_some_and(|object| {
        object.get("name").and_then(Value::as_str) == Some(name.as_str())
    }) && missing == 0;
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": copy_id,
        "sourceShapeId": shape_id,
        "pageId": shape.page_id,
        "frameId": frame_id,
        "name": name,
        "copiedShapes": copies.len(),
        "updateCalls": 1,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// The ids of the shape subtree: the shape itself, then its descendants
/// parents-first (the `shapes` walk of `files::descendant_ids`).
fn subtree_ids(file: &Value, shape: &files::ShapeRef) -> Vec<String> {
    let mut ids = vec![shape.id.clone()];
    if let Ok(Some(page)) = files::find_page(file, &shape.page_id) {
        ids.extend(files::descendant_ids(page, &shape.id));
    }
    ids
}

/// Copies `subtree` with fresh ids, parents before their children: `parentId`,
/// `frameId` and the `shapes` child lists follow the copies. The root copy
/// carries `name`.
fn clone_subtree(
    file_id: &str,
    shape_id: &str,
    name: &str,
    subtree: &[String],
    file: &Value,
) -> Result<Vec<(String, Value)>, PenpotterError> {
    let mut remap: HashMap<String, String> = HashMap::new();
    let mut objects: Vec<Value> = Vec::with_capacity(subtree.len());
    for id in subtree {
        let Some(object) = files::find_shape_object(file, id)? else {
            return Err(PenpotterError::new(
                ErrorCode::InvalidArguments,
                format!("shape {id} of the subtree of {shape_id} has no object map in {file_id}"),
                false,
            ));
        };
        remap.insert(id.clone(), files::new_uuid()?);
        objects.push(object.clone());
    }
    let mut out = Vec::with_capacity(subtree.len());
    for (index, (old_id, object)) in subtree.iter().zip(objects).enumerate() {
        let new_id = remap.get(old_id).cloned().unwrap_or_default();
        let mut copy = object;
        copy["id"] = json!(new_id);
        if index == 0 {
            copy["name"] = json!(name);
        }
        for key in ["parentId", "frameId"] {
            if let Some(mapped) = copy
                .get(key)
                .and_then(Value::as_str)
                .and_then(|id| remap.get(id))
            {
                copy[key] = json!(mapped);
            }
        }
        if let Some(children) = copy.get("shapes").and_then(Value::as_array).cloned() {
            let mapped: Vec<Value> = children
                .iter()
                .map(|child| match child.as_str().and_then(|id| remap.get(id)) {
                    Some(mapped) => json!(mapped),
                    None => child.clone(),
                })
                .collect();
            copy["shapes"] = Value::Array(mapped);
        }
        out.push((new_id, copy));
    }
    Ok(out)
}

/// Reparents one shape with one Transit-encoded `mov-objects` change and
/// verifies the stored shape and both child lists by reading the file back:
/// the shape's `parentId`, the new parent's `shapes` list (at `index` when
/// given) and the old parent's list without the shape. An `index` beyond the
/// parent's insertion slots is refused before any write.
fn move_shape(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_move_shape", args)?;
    args.allow(&["fileId", "shapeId", "parentId", "index"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let parent_id = args.required_string("parentId")?;
    let index = args.optional_u64("index")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let Some(shape) = files::find_shape(&before, &shape_id)? else {
        return Err(args.invalid(&format!(
            "shape {shape_id} is not in file {}",
            revision.id
        )));
    };
    place::refuse_root_frame(&args, &before, &shape)?;
    let Some(parent) = files::find_shape(&before, &parent_id)? else {
        return Err(args.invalid(&format!(
            "parent {parent_id} is not in file {}",
            revision.id
        )));
    };
    if parent.page_id != shape.page_id {
        return Err(args.invalid(&format!(
            "parent {parent_id} is not on page {}",
            shape.page_id
        )));
    }
    if parent_id == shape_id {
        return Err(args.invalid(&format!(
            "shape {shape_id} cannot become its own parent"
        )));
    }
    let Some(page) = files::find_page(&before, &shape.page_id)? else {
        return Err(args.invalid(&format!(
            "page {} is not in file {}",
            shape.page_id, revision.id
        )));
    };
    if files::descendant_ids(page, &shape_id)
        .iter()
        .any(|id| id == &parent_id)
    {
        return Err(args.invalid(&format!(
            "parent {parent_id} is a descendant of shape {shape_id}"
        )));
    }
    if !matches!(parent.kind.as_str(), "frame" | "group" | "bool") {
        return Err(args.invalid(&format!(
            "parent {parent_id} is a {} — only a frame, group or bool can hold children",
            parent.kind
        )));
    }
    let previous_parent = files::find_shape_object(&before, &shape_id)?
        .and_then(|object| object.get("parentId"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(at) = index {
        // `index` counts the insertion slots of the new parent: its children,
        // minus the moved shape itself when it already lives there. An
        // out-of-range index is refused instead of being sent to Penpot, whose
        // clamping would not match the read-back check below.
        let children = files::find_shape_object(&before, &parent_id)?
            .map(child_ids)
            .unwrap_or_default()
            .len();
        let slots = if previous_parent.as_deref() == Some(parent_id.as_str()) {
            children.saturating_sub(1)
        } else {
            children
        };
        if at as usize > slots {
            return Err(args.invalid(&format!(
                "index {at} is beyond the {slots} insertion slots of parent {parent_id}"
            )));
        }
    }

    let change = transit::mov_objects_change(
        &shape.page_id,
        &parent_id,
        std::slice::from_ref(&shape_id),
        index,
    );
    let back = edit::apply_transit(http, config, &file_id, &revision, &[change])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let parent_ok = stored.is_some_and(|object| {
        object.get("parentId").and_then(Value::as_str) == Some(parent_id.as_str())
    });
    let placed = files::find_shape_object(&back.file, &parent_id)?
        .and_then(|object| object.get("shapes"))
        .and_then(Value::as_array)
        .is_some_and(|list| match index {
            Some(at) => list.get(at as usize).and_then(Value::as_str) == Some(shape_id.as_str()),
            None => list.iter().any(|id| id.as_str() == Some(shape_id.as_str())),
        });
    let previous_ok = match previous_parent.as_deref() {
        Some(old) if old != parent_id => files::find_shape_object(&back.file, old)?
            .is_none_or(|object| !child_ids(object).iter().any(|child| child == &shape_id)),
        _ => true,
    };
    let mut payload = json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "parentId": parent_id,
        "previousParentId": previous_parent,
        "verified": parent_ok && placed && previous_ok,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    });
    if let Some(index) = index {
        payload["index"] = json!(index);
    }
    Ok(payload)
}

/// The child ids of a shape's `shapes` list, in order.
pub fn child_ids(object: &Value) -> Vec<String> {
    object
        .get("shapes")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The frame a shape under `parent_id` belongs to: the parent itself when it
/// is a frame, otherwise the parent's own `frameId`.
pub fn parent_frame(file: &Value, parent_id: &str) -> Result<String, PenpotterError> {
    let parent = files::find_shape_object(file, parent_id)?.ok_or_else(|| {
        PenpotterError::new(
            ErrorCode::InvalidArguments,
            format!("parent {parent_id} has no object map"),
            false,
        )
    })?;
    if parent.get("type").and_then(Value::as_str) == Some("frame") {
        return Ok(parent_id.to_string());
    }
    Ok(parent
        .get("frameId")
        .and_then(Value::as_str)
        .unwrap_or(files::NIL_FRAME_ID)
        .to_string())
}
