//! Page write tools: creating, renaming, deleting and duplicating a page of a
//! Penpot file.
//!
//! A page is written with the page changes of the update-file protocol
//! (`add-page`, `mod-page`, `del-page`). Duplicating a page is `add-page` plus
//! one cloned `add-obj` per object: every copy gets a fresh id and the parent,
//! frame and children references follow the copy. The page's own root frame is
//! never copied — every page has one.

use std::collections::HashMap;

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::{Args, NAME_MAX_CHARS};
use crate::change;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 4] = [
    "penpot_create_page",
    "penpot_rename_page",
    "penpot_delete_page",
    "penpot_duplicate_page",
];

/// Runs one page tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_create_page" => create_page(http, config, args),
        "penpot_rename_page" => rename_page(http, config, args),
        "penpot_delete_page" => delete_page(http, config, args),
        "penpot_duplicate_page" => duplicate_page(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a page tool"),
            false,
        )),
    }
}

/// The page of `page_id`: its summary (name and object count) and its stored
/// object map, from one lookup — or the invalid-arguments error naming it.
fn stored_page<'a>(
    args: &Args,
    file: &'a Value,
    file_id: &str,
    page_id: &str,
) -> Result<(files::PageSummary, &'a Value), PenpotterError> {
    let Some(page) = files::find_page(file, page_id)? else {
        return Err(args.invalid(&format!("page {page_id} is not in file {file_id}")));
    };
    let name = page
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let objects = files::page_objects(page).len();
    Ok((
        files::PageSummary {
            id: page_id.to_string(),
            name,
            objects,
        },
        page,
    ))
}

/// Creates one empty page (`add-page`) and verifies it by reading the file back.
fn create_page(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_create_page", args)?;
    args.allow(&["fileId", "name"])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let page_id = files::new_uuid()?;
    let edit = files::add_page(&page_id, &name);
    let back = edit::apply(http, config, &file_id, &revision, &[edit])?;
    let observed = files::pages(&back.file)?
        .into_iter()
        .find(|page| page.id == page_id);
    Ok(json!({
        "fileId": back.revision.id,
        "pageId": page_id,
        "name": name,
        "verified": observed.is_some_and(|page| page.name == name),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Renames one page (`mod-page`) and verifies it by reading the file back.
fn rename_page(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_rename_page", args)?;
    args.allow(&["fileId", "pageId", "name"])?;
    let file_id = args.required_string("fileId")?;
    let page_id = args.required_string("pageId")?;
    let name = args.required_name()?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let (page, _) = stored_page(&args, &before, &revision.id, &page_id)?;
    let edit = files::mod_page(&page_id, &name);
    let back = edit::apply(http, config, &file_id, &revision, &[edit])?;
    let observed = files::pages(&back.file)?
        .into_iter()
        .find(|page| page.id == page_id)
        .map(|page| page.name);
    Ok(json!({
        "fileId": back.revision.id,
        "pageId": page_id,
        "previousName": page.name,
        "name": name,
        "observedName": observed,
        "verified": observed.as_deref() == Some(name.as_str()),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Deletes one page (`del-page`) and verifies the removal by reading the file
/// back. The file's only page is refused, and a page that still holds shapes
/// beyond its root frame needs the explicit `recursive` opt-in.
fn delete_page(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_delete_page", args)?;
    args.allow(&["fileId", "pageId", "recursive"])?;
    let file_id = args.required_string("fileId")?;
    let page_id = args.required_string("pageId")?;
    let recursive = args.optional_bool("recursive")?.unwrap_or(false);

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let pages = files::pages(&before)?;
    let (page, page_value) = stored_page(&args, &before, &revision.id, &page_id)?;
    if pages.len() == 1 {
        return Err(args.invalid(&format!(
            "page {page_id} is the only page of file {file_id} and cannot be deleted"
        )));
    }
    let root = files::root_frame_id(&page_id, page_value);
    let shapes = files::page_objects(page_value)
        .iter()
        .filter(|(id, _)| id != &page_id && id != &root)
        .count();
    if shapes > 0 && !recursive {
        return Err(args.invalid(&format!(
            "page {page_id} holds {shapes} shapes; pass recursive: true to delete it"
        )));
    }

    let edit = files::del_page(&page_id);
    let back = edit::apply(http, config, &file_id, &revision, &[edit])?;
    let remaining = files::pages(&back.file)?
        .into_iter()
        .any(|page| page.id == page_id);
    Ok(json!({
        "fileId": back.revision.id,
        "pageId": page_id,
        "previousName": page.name,
        "deletedShapes": shapes,
        "verified": !remaining,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Duplicates one page: `add-page` for the copy plus one cloned `add-obj` per
/// object, parents before their children. Verifies the copy by reading the
/// file back.
fn duplicate_page(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_duplicate_page", args)?;
    args.allow(&["fileId", "pageId", "name"])?;
    let file_id = args.required_string("fileId")?;
    let page_id = args.required_string("pageId")?;
    let wanted_name = args.optional_string("name")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let (page, page_value) = stored_page(&args, &before, &revision.id, &page_id)?;
    let name = match wanted_name {
        Some(name) => name,
        None if page.name.trim().is_empty() => "Copy".to_string(),
        None => format!("{} copy", page.name),
    };
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(args.invalid(&format!(
            "argument name must be at most {NAME_MAX_CHARS} characters"
        )));
    }
    let new_page_id = files::new_uuid()?;
    let copies = clone_objects(&page_id, &new_page_id, page_value)?;
    let mut changes = vec![files::add_page(&new_page_id, &name)];
    for (id, object) in &copies {
        let frame_id = object
            .get("frameId")
            .and_then(Value::as_str)
            .unwrap_or(files::NIL_FRAME_ID);
        changes.push(files::add_obj(id, &new_page_id, frame_id, object.clone()));
    }
    let back = edit::apply(http, config, &file_id, &revision, &changes)?;

    let page_exists = files::pages(&back.file)?
        .into_iter()
        .any(|page| page.id == new_page_id);
    let mut missing = 0usize;
    for (id, _) in &copies {
        if files::find_shape(&back.file, id)?.is_none() {
            missing += 1;
        }
    }
    Ok(json!({
        "fileId": back.revision.id,
        "pageId": new_page_id,
        "sourcePageId": page_id,
        "name": name,
        "copiedShapes": copies.len(),
        "verified": page_exists && missing == 0,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Copies the objects of a page with fresh ids, parents before their
/// children. The page's own root frame stays behind: every page has its own,
/// so every reference to the source root frame is rewritten to the nil-uuid
/// root frame of the new page.
fn clone_objects(
    page_id: &str,
    new_page_id: &str,
    page: &Value,
) -> Result<Vec<(String, Value)>, PenpotterError> {
    let root = files::root_frame_id(page_id, page);
    let entries: Vec<(String, &Value)> = files::page_objects(page)
        .into_iter()
        .filter(|(id, _)| id != page_id && id != &root)
        .collect();
    let mut remap: HashMap<String, String> = HashMap::new();
    for (id, _) in &entries {
        remap.insert(id.clone(), files::new_uuid()?);
    }
    let mut references = remap.clone();
    references.insert(root, files::NIL_FRAME_ID.to_string());
    let ordered = parents_first(page_id, &entries, &remap)?;
    let mut out = Vec::with_capacity(entries.len());
    for index in ordered {
        let (old_id, object) = &entries[index];
        let new_id = remap.get(old_id).cloned().ok_or_else(|| {
            invalid_page(format!("page {page_id}: no fresh id for shape {old_id}"))
        })?;
        let mut copy = (*object).clone();
        copy["id"] = json!(new_id);
        if copy.get("pageId").is_some() {
            copy["pageId"] = json!(new_page_id);
        }
        for key in ["parentId", "frameId"] {
            if let Some(mapped) = copy
                .get(key)
                .and_then(Value::as_str)
                .and_then(|id| references.get(id))
            {
                copy[key] = json!(mapped);
            }
        }
        if let Some(children) = copy.get("shapes").and_then(Value::as_array).cloned() {
            let mapped: Vec<Value> = children
                .iter()
                .map(|child| match child.as_str().and_then(|id| references.get(id)) {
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

/// The indices of `entries` in an order that puts every parent before its
/// children; objects whose parent is outside the page keep their source order.
/// A parent cycle is refused: the add-obj changes would name parents that are
/// not added yet.
fn parents_first(
    page_id: &str,
    entries: &[(String, &Value)],
    remap: &HashMap<String, String>,
) -> Result<Vec<usize>, PenpotterError> {
    let mut pending: Vec<usize> = (0..entries.len()).collect();
    let mut ordered: Vec<usize> = Vec::with_capacity(entries.len());
    let mut emitted: Vec<String> = Vec::with_capacity(entries.len());
    while !pending.is_empty() {
        let before = pending.len();
        pending.retain(|&index| {
            let parent = entries[index].1.get("parentId").and_then(Value::as_str);
            let ready = parent.is_none_or(|parent| {
                !remap.contains_key(parent) || emitted.iter().any(|id| id == parent)
            });
            if ready {
                emitted.push(entries[index].0.clone());
                ordered.push(index);
            }
            !ready
        });
        if pending.len() == before {
            return Err(invalid_page(format!(
                "page {page_id} carries a parent cycle and cannot be duplicated"
            )));
        }
    }
    Ok(ordered)
}

/// The invalid-arguments error of a page whose objects cannot be cloned.
fn invalid_page(message: String) -> PenpotterError {
    PenpotterError::new(ErrorCode::InvalidArguments, message, false)
}
