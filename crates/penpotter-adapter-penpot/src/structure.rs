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
    let Some(shape_object) = files::find_shape_object(&before, &shape_id)? else {
        return Err(args.invalid(&format!("shape {shape_id} has no object map")));
    };
    place::refuse_root_frame(&args, &before, &shape)?;
    // A component main cannot be cloned verbatim: the copy would claim the
    // same component as its main instance, which Penpot refuses with a bare
    // `referential-integrity` error. Penpot's own UI creates a new component
    // from the copy instead (proved live 2026-12-31).
    if shape_object.get("mainInstance").and_then(Value::as_bool) == Some(true) {
        return Err(args.invalid(&format!(
            "shape {shape_id} is the main instance of a component: duplicating it would create a new component, which this tool does not do"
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

    let subtree = subtree_ids(&before, &shape);
    // A component main anywhere in the subtree cannot be cloned verbatim
    // either: the copy would be a second main of the same component, which
    // Penpot refuses with a bare `referential-integrity` error.
    for id in &subtree {
        if files::find_shape_object(&before, id)?
            .and_then(|object| object.get("mainInstance"))
            .and_then(Value::as_bool)
            == Some(true)
        {
            return Err(args.invalid(&format!(
                "the subtree of {shape_id} contains the component main instance {id}: duplicating it would create a new component, which this tool does not do"
            )));
        }
    }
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
    // A copy stays linked to a component only when it is an instance head
    // (`componentId`) or sits under one inside the copied subtree: then it is
    // another instance of the same component (Penpot carries its
    // `duplicating-component?` flag down the subtree). Every other copied
    // shape loses all component links (Penpot's `detach-shape`): a copy that
    // kept `shapeRef` would be a second child of the copy referring to the
    // same main shape (`duplicate-ref`).
    // The parent inside the copied subtree comes from the `shapes` walk
    // (the structural tree Penpot recurses over), not from `parentId`.
    let mut parent_of: HashMap<String, String> = HashMap::new();
    for (id, object) in subtree.iter().zip(objects.iter()) {
        if let Some(children) = object.get("shapes").and_then(Value::as_array) {
            for child in children {
                if let Some(child) = child.as_str() {
                    parent_of.insert(child.to_string(), id.clone());
                }
            }
        }
    }
    let mut linked: HashMap<String, bool> = HashMap::new();
    let mut out = Vec::with_capacity(objects.len());
    for (index, (old_id, object)) in subtree.iter().zip(objects).enumerate() {
        let new_id = remap.get(old_id).cloned().unwrap_or_default();
        let under_head = parent_of
            .get(old_id)
            .and_then(|parent| linked.get(parent))
            .copied()
            .unwrap_or(false);
        let keeps = under_head
            || object.get("componentId").and_then(Value::as_str).is_some();
        linked.insert(old_id.clone(), keeps);
        let mut copy = object;
        copy["id"] = json!(new_id);
        if !keeps {
            if let Some(map) = copy.as_object_mut() {
                for key in [
                    "componentId",
                    "componentFile",
                    "componentRoot",
                    "mainInstance",
                    "remoteSynced",
                    "shapeRef",
                    "touched",
                ] {
                    map.remove(key);
                }
            }
        }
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
    let shape_object = files::find_shape_object(&before, &shape_id)?;
    let previous_parent = shape_object
        .as_ref()
        .and_then(|object| object.get("parentId"))
        .and_then(Value::as_str)
        .map(str::to_string);
    // Penpot's `valid-move?` gate silently skips a move whose origin or target
    // parent is inside a component copy, and a move that would nest a
    // component inside itself (proved live 2026-12-31: HTTP 200, no effect on
    // the file). Refuse both here instead of sending a change that does
    // nothing, and before any revision bump.
    if let Some(old) = previous_parent.as_deref() {
        if files::find_shape_object(&before, old)?.is_some_and(in_component_copy) {
            return Err(args.invalid(&format!(
                "shape {shape_id} is inside a component copy: Penpot keeps the structure of a copy in sync with its main and ignores the move"
            )));
        }
    }
    if files::find_shape_object(&before, &parent_id)?.is_some_and(in_component_copy) {
        return Err(args.invalid(&format!(
            "parent {parent_id} is inside a component copy: Penpot keeps the structure of a copy in sync with its main and ignores the move"
        )));
    }
    if component_nesting_loop(&before, page, &shape_id, &parent_id)? {
        return Err(args.invalid(&format!(
            "moving {shape_id} under {parent_id} would nest a component inside itself"
        )));
    }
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

/// Whether `object` is part of a component copy: a shape that carries
/// `shapeRef` (Penpot's `in-component-copy?`). A main instance and a plain
/// shape carry none.
pub fn in_component_copy(object: &Value) -> bool {
    object.get("shapeRef").and_then(Value::as_str).is_some()
}

/// The `componentId`s of a shape subtree (the shape and its descendants).
fn subtree_component_ids(
    file: &Value,
    page: &Value,
    root: &str,
) -> Result<Vec<String>, PenpotterError> {
    let mut ids = vec![root.to_string()];
    ids.extend(files::descendant_ids(page, root));
    let mut out = Vec::new();
    for id in ids {
        if let Some(component) = files::find_shape_object(file, &id)?.and_then(|object| {
            object
                .get("componentId")
                .and_then(Value::as_str)
                .map(str::to_string)
        }) {
            out.push(component);
        }
    }
    Ok(out)
}

/// The `componentId`s of `start` and its ancestors.
fn ancestor_component_ids(file: &Value, start: &str) -> Result<Vec<String>, PenpotterError> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut current = Some(start.to_string());
    while let Some(id) = current {
        if id == files::NIL_FRAME_ID || !seen.insert(id.clone()) {
            break;
        }
        let Some(object) = files::find_shape_object(file, &id)? else {
            break;
        };
        if let Some(component) = object.get("componentId").and_then(Value::as_str) {
            out.push(component.to_string());
        }
        current = object
            .get("parentId")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    Ok(out)
}

/// Whether moving `shape_id` under `parent_id` would nest a component inside
/// itself (Penpot's `components-nesting-loop?`): the moved subtree and the
/// target's ancestor chain name the same component. Penpot ignores such a
/// move silently.
fn component_nesting_loop(
    file: &Value,
    page: &Value,
    shape_id: &str,
    parent_id: &str,
) -> Result<bool, PenpotterError> {
    let moved = subtree_component_ids(file, page, shape_id)?;
    if moved.is_empty() {
        return Ok(false);
    }
    let parents = ancestor_component_ids(file, parent_id)?;
    Ok(moved.iter().any(|component| parents.contains(component)))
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
