//! Structural shape tools: duplicating a shape subtree, moving a shape to
//! another parent (and to a position in that parent's child list).
//!
//! Duplicating is one `add-obj` change per object of the subtree, parents
//! before their children: every copy gets a fresh id, the new name goes on the
//! root copy, and everything else (geometry, fills, text content) travels with
//! the copy. Moving is one `mov-objects` change.

use std::collections::HashMap;

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::{Args, NAME_MAX_CHARS};
use crate::change;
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
    let root_parent = copies[0]
        .1
        .get("parentId")
        .and_then(Value::as_str)
        .unwrap_or(files::NIL_FRAME_ID)
        .to_string();
    let external_parent = if root_parent != frame_id {
        let children = files::find_shape_object(&before, &root_parent)?
            .map(child_ids)
            .unwrap_or_default();
        Some((root_parent, children))
    } else {
        None
    };
    let back = if copies.len() == 1 && external_parent.is_none() {
        // A leaf directly in its frame: one add-obj and Penpot registers it in
        // the frame's list.
        let add = files::add_obj(&copy_id, &shape.page_id, &frame_id, copies[0].1.clone());
        edit::apply(http, config, &file_id, &revision, &[add])?
    } else {
        let frame_children = files::find_shape_object(&before, &frame_id)?
            .map(child_ids)
            .unwrap_or_default();
        let context = SubtreeContext {
            file_id: &file_id,
            revision: &revision,
            page_id: &shape.page_id,
            frame_id: &frame_id,
            frame_children,
            external_parent,
        };
        duplicate_subtree(http, config, &context, &copies)?
    };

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

/// Reparents one shape and, when `index` is given, places it at that position
/// of the new parent's `shapes` list: the moved shape, both parents' lists
/// and the frame are written explicitly (`mod-obj` sets), because Penpot sets
/// only what a change names. The stored shape and the parent list are
/// verified by reading the file back.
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

    let changes = reparent_changes(
        &before,
        &shape.page_id,
        &parent_id,
        std::slice::from_ref(&shape_id),
        index,
    )?;
    let back = edit::apply_transit(http, config, &file_id, &revision, &changes)?;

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
    let mut payload = json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "parentId": parent_id,
        "previousParentId": previous_parent,
        "verified": parent_ok && placed,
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

/// The changes that move `shape_ids` under `parent_id`: every moved shape gets
/// the new `parentId` and the parent's `frameId`, the old parents' `shapes`
/// lists lose the ids and the new parent's list carries them at `index` (at
/// the end when no index is given).
fn reparent_changes(
    file: &Value,
    page_id: &str,
    parent_id: &str,
    shape_ids: &[String],
    index: Option<u64>,
) -> Result<Vec<Value>, PenpotterError> {
    let frame_id = parent_frame(file, parent_id)?;
    let mut changes = Vec::new();
    let mut old_lists: Vec<(String, Vec<String>)> = Vec::new();
    for id in shape_ids {
        let Some(object) = files::find_shape_object(file, id)? else {
            continue;
        };
        changes.push(transit::mod_obj_set_transit(
            page_id,
            id,
            &[
                ("parent-id", transit::uuid(parent_id)),
                ("frame-id", transit::uuid(&frame_id)),
            ],
        ));
        let old_parent = object
            .get("parentId")
            .and_then(Value::as_str)
            .unwrap_or(files::NIL_FRAME_ID)
            .to_string();
        if old_parent == parent_id {
            continue;
        }
        if !old_lists.iter().any(|(parent, _)| *parent == old_parent) {
            let list = files::find_shape_object(file, &old_parent)?
                .map(child_ids)
                .unwrap_or_default();
            old_lists.push((old_parent.clone(), list));
        }
        if let Some((_, list)) = old_lists
            .iter_mut()
            .find(|(parent, _)| *parent == old_parent)
        {
            list.retain(|child| child != id);
        }
    }
    for (old_parent, list) in &old_lists {
        if files::find_shape_object(file, old_parent)?.is_some() {
            changes.push(transit::mod_obj_set_transit(
                page_id,
                old_parent,
                &[("shapes", transit::uuid_list(list))],
            ));
        }
    }
    let parent = files::find_shape_object(file, parent_id)?
        .cloned()
        .unwrap_or(Value::Null);
    let mut list = child_ids(&parent);
    list.retain(|child| !shape_ids.contains(child));
    match index {
        Some(at) => {
            let position = (at as usize).min(list.len());
            for (offset, id) in shape_ids.iter().enumerate() {
                list.insert((position + offset).min(list.len()), id.clone());
            }
        }
        None => list.extend(shape_ids.iter().cloned()),
    }
    changes.push(transit::mod_obj_set_transit(
        page_id,
        parent_id,
        &[("shapes", transit::uuid_list(&list))],
    ));
    Ok(changes)
}

/// Adds a cloned subtree: every copy is added flat into the target frame
/// (`add-obj`, which registers it there), then one Transit change set rebuilds
/// the nesting: every container copy lists its copied children, every nested
/// copy gets its copied parent, the frame lists only the top-level copies and
/// a parent outside the subtree lists the root copy. The fix-up set travels in
/// one `update-file` call, so Penpot tests the referential integrity of the
/// finished state.
/// The fixed context of one subtree clone: the file read, the page, the target
/// frame, the frame's children before the clone and — when the duplicated
/// shape sits in a group — that parent and its children.
struct SubtreeContext<'a> {
    file_id: &'a str,
    revision: &'a files::FileRevision,
    page_id: &'a str,
    frame_id: &'a str,
    frame_children: Vec<String>,
    external_parent: Option<(String, Vec<String>)>,
}

fn duplicate_subtree(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    context: &SubtreeContext<'_>,
    copies: &[(String, Value)],
) -> Result<edit::ReadBack, PenpotterError> {
    let page_id = context.page_id;
    let frame_id = context.frame_id;
    let mut adds = Vec::with_capacity(copies.len());
    for (id, object) in copies {
        let mut flat = object.clone();
        flat["parentId"] = json!(frame_id);
        flat["frameId"] = json!(frame_id);
        if flat.get("shapes").is_some() {
            flat["shapes"] = json!([]);
        }
        adds.push(files::add_obj(id, page_id, frame_id, flat));
    }
    let after_add = edit::apply(http, config, context.file_id, context.revision, &adds)?;

    let mut fixups: Vec<Value> = Vec::new();
    let mut top_level: Vec<String> = Vec::new();
    for (id, object) in copies {
        let parent = object
            .get("parentId")
            .and_then(Value::as_str)
            .unwrap_or(files::NIL_FRAME_ID)
            .to_string();
        if parent == frame_id {
            top_level.push(id.clone());
        } else {
            let nested_frame = object
                .get("frameId")
                .and_then(Value::as_str)
                .unwrap_or(frame_id);
            fixups.push(transit::mod_obj_set_transit(
                page_id,
                id,
                &[
                    ("parent-id", transit::uuid(&parent)),
                    ("frame-id", transit::uuid(nested_frame)),
                ],
            ));
        }
        if let Some(children) = object.get("shapes").and_then(Value::as_array) {
            if !children.is_empty() {
                let ids: Vec<String> = children
                    .iter()
                    .filter_map(|child| child.as_str().map(str::to_string))
                    .collect();
                fixups.push(transit::mod_obj_set_transit(
                    page_id,
                    id,
                    &[("shapes", transit::uuid_list(&ids))],
                ));
            }
        }
    }
    let mut frame_list = context.frame_children.clone();
    frame_list.extend(top_level);
    fixups.push(transit::mod_obj_set_transit(
        page_id,
        frame_id,
        &[("shapes", transit::uuid_list(&frame_list))],
    ));
    if let Some((parent_id, children)) = &context.external_parent {
        // The duplicated shape sits in a group outside the subtree: the group
        // has to list the root copy.
        let mut list = children.clone();
        list.push(copies[0].0.clone());
        fixups.push(transit::mod_obj_set_transit(
            page_id,
            parent_id,
            &[("shapes", transit::uuid_list(&list))],
        ));
    }
    edit::apply_transit(http, config, context.file_id, &after_add.revision, &fixups)
}
