//! Penpot file model subset and the `update-file` change protocol.
//!
//! The REST API edits files through changes (event sourcing): `get-file`
//! answers the file with its `revn`/`vern`, and `update-file` applies a vector
//! of changes against exactly that revision. This module is the pure file-model
//! reader: reading the revision envelope, selecting an editable shape and
//! resolving pages. The change builders live in [`crate::changes`] and are
//! re-exported here so the write tools keep one path; the diagnostic
//! projections live in [`crate::diagnostics`] and are imported from there. No
//! I/O happens here.
//!
//! A `get-file` answer carries the pages either as `data.pages-index` (object
//! keyed by page id) or as `data.pages` (array of page objects); both shapes
//! are accepted, and so are objects given as a map or as an array.
//!
//! Schema provenance (penpot/penpot): `backend/src/app/rpc/commands/files_update.clj`
//! (`update-file` params), `common/src/app/common/files/changes.cljc`
//! (`schema:change`, `mod-obj`), `docs/technical-guide/developer/abstraction-levels.md`
//! (idempotence + minimal scope rules).

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::Value;

pub use crate::changes::{
    add_obj, add_obj_in_parent, add_page, del_obj, del_page, mod_obj_set, mod_page,
    new_session_id, new_uuid, update_file_body,
};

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

/// `(page-id, page)` pairs of a `get-file` answer, from `data.pages-index`
/// (object keyed by page id) or `data.pages` (array of page objects).
pub(crate) fn page_entries(file: &Value) -> Result<Vec<(String, &Value)>, PenpotterError> {
    let data = file
        .get("data")
        .ok_or_else(|| protocol("file answer has no `data` object"))?;
    for key in ["pagesIndex", "pages-index"] {
        if let Some(index) = data.get(key).and_then(Value::as_object) {
            return Ok(index.iter().map(|(id, page)| (id.clone(), page)).collect());
        }
    }
    if let Some(list) = data.get("pages").and_then(Value::as_array) {
        let mut out = Vec::with_capacity(list.len());
        for page in list {
            let id = page
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            out.push((id, page));
        }
        return Ok(out);
    }
    Err(protocol(
        "file answer has neither `data.pagesIndex`, `data.pages-index` nor `data.pages`",
    ))
}

/// `(shape-id, shape)` pairs of a page, from an `objects` map or an
/// `objects` array.
pub fn page_objects(page: &Value) -> Vec<(String, &Value)> {
    if let Some(map) = page.get("objects").and_then(Value::as_object) {
        return map.iter().map(|(id, shape)| (id.clone(), shape)).collect();
    }
    if let Some(list) = page.get("objects").and_then(Value::as_array) {
        return list
            .iter()
            .filter_map(|shape| {
                shape
                    .get("id")
                    .and_then(Value::as_str)
                    .map(|id| (id.to_string(), shape))
            })
            .collect();
    }
    Vec::new()
}

/// Page id, name and object count for every page, in file order.
pub fn pages(file: &Value) -> Result<Vec<PageSummary>, PenpotterError> {
    let entries = page_entries(file)?;
    let mut out = Vec::with_capacity(entries.len());
    for (id, page) in entries {
        let name = page
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let objects = page_objects(page).len();
        out.push(PageSummary { id, name, objects });
    }
    Ok(out)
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
    let entries = page_entries(file)?;
    let mut fallback: Option<ShapeRef> = None;
    for (page_id, page) in entries {
        for (id, shape) in page_objects(page) {
            // The page's root frame carries the page id; never touch it.
            if id == page_id {
                continue;
            }
            let candidate = shape_ref(&page_id, &id, shape);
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

/// Every addressable shape across all pages (id, type, name, page), in file
/// order. Used by the spike to show what a rename could target.
pub fn list_shapes(file: &Value) -> Result<Vec<ShapeRef>, PenpotterError> {
    let mut out = Vec::new();
    for (page_id, page) in page_entries(file)? {
        for (id, shape) in page_objects(page) {
            if id == page_id {
                continue;
            }
            out.push(shape_ref(&page_id, &id, shape));
        }
    }
    Ok(out)
}

/// Looks up one shape by id across all pages.
pub fn find_shape(file: &Value, shape_id: &str) -> Result<Option<ShapeRef>, PenpotterError> {
    for (page_id, page) in page_entries(file)? {
        for (id, shape) in page_objects(page) {
            if id == shape_id {
                return Ok(Some(shape_ref(&page_id, &id, shape)));
            }
        }
    }
    Ok(None)
}

/// One page by id, from a `get-file` answer.
pub fn find_page<'a>(file: &'a Value, page_id: &str) -> Result<Option<&'a Value>, PenpotterError> {
    Ok(page_entries(file)?
        .into_iter()
        .find(|(id, _)| id == page_id)
        .map(|(_, page)| page))
}

/// Ids of every descendant of one shape on a page, breadth-first in the order
/// of each `shapes` child list, without duplicates. The shape itself is not
/// included. The traversal follows the `shapes` arrays only — the same walk
/// Penpot's `delete-shape` does (`get-children-ids`); a child that points at
/// its parent by `parentId` alone is not part of it.
pub fn descendant_ids(page: &Value, shape_id: &str) -> Vec<String> {
    let entries = page_objects(page);
    let mut out: Vec<String> = Vec::new();
    let mut queue: Vec<String> = vec![shape_id.to_string()];
    let mut index = 0;
    while index < queue.len() {
        let current = queue[index].clone();
        index += 1;
        let children: Vec<String> = entries
            .iter()
            .find(|(id, _)| *id == current)
            .and_then(|(_, shape)| shape.get("shapes"))
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|child| child.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        for id in children {
            if id == shape_id || out.contains(&id) {
                continue;
            }
            out.push(id.clone());
            queue.push(id);
        }
    }
    out
}

/// The `data` object of a `get-file` answer; a missing one is a protocol
/// error.
fn data_of(file: &Value) -> Result<&Value, PenpotterError> {
    file.get("data")
        .ok_or_else(|| protocol("file answer has no `data` object"))
}

/// One library section of a `get-file` answer (`data.colors`,
/// `data.typographies` or `data.components`): its entries as `(id, item)`
/// pairs, in file order. A section the answer does not carry is empty (Penpot
/// omits `data.typographies` in files without typographies); a section of
/// another JSON type is a protocol error.
pub fn library_entries<'a>(
    file: &'a Value,
    key: &str,
) -> Result<Vec<(String, &'a Value)>, PenpotterError> {
    match data_of(file)?.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(map)) => Ok(map.iter().map(|(id, item)| (id.clone(), item)).collect()),
        Some(_) => Err(protocol(format!("`data.{key}` is not an object"))),
    }
}

/// One token set of a `get-file` answer: the token type (`color`, `spacing`,
/// …), the set name (`primitive`, `semantic`, …) and how many tokens the set
/// holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSet {
    pub kind: String,
    pub set: String,
    pub tokens: usize,
}

/// Every token set of a `get-file` answer, from `data.tokensLib` (a map of
/// token type → set name → tokens), in file order.
///
/// The token library layout is not verified against a live answer yet, so the
/// reader is deliberately tolerant: a missing, `null` or unexpected library, a
/// token type that is not a map and a set that is not a map all yield fewer
/// sets instead of failing the whole library answer. A missing `data` object
/// stays a protocol error.
pub fn token_sets(file: &Value) -> Result<Vec<TokenSet>, PenpotterError> {
    let Some(types) = data_of(file)?.get("tokensLib").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (kind, sets) in types {
        let Some(sets) = sets.as_object() else {
            continue;
        };
        for (set, tokens) in sets {
            out.push(TokenSet {
                kind: kind.clone(),
                set: set.clone(),
                tokens: tokens.as_object().map(|map| map.len()).unwrap_or(0),
            });
        }
    }
    Ok(out)
}

/// `data.tokensStatus` as stored; `null` when the file carries none.
pub fn tokens_status(file: &Value) -> Result<Value, PenpotterError> {
    Ok(data_of(file)?
        .get("tokensStatus")
        .cloned()
        .unwrap_or(Value::Null))
}

/// The id Penpot stores the root frame of every page under.
pub const NIL_FRAME_ID: &str = "00000000-0000-0000-0000-000000000000";

/// The root frame of a page: Penpot stores it under the nil UUID and it lists
/// the page's top-level objects in `shapes`. Falls back to the page id and
/// then to the first frame of the page, so an unusual answer still resolves.
pub fn root_frame_id(page_id: &str, page: &Value) -> String {
    let entries = page_objects(page);
    let frame = |wanted: &str| {
        entries
            .iter()
            .find(|(id, shape)| {
                id == wanted && shape.get("type").and_then(Value::as_str) == Some("frame")
            })
            .map(|(id, _)| id.clone())
    };
    if let Some(id) = frame(NIL_FRAME_ID) {
        return id;
    }
    if let Some(id) = frame(page_id) {
        return id;
    }
    entries
        .iter()
        .find(|(_, shape)| shape.get("type").and_then(Value::as_str) == Some("frame"))
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| page_id.to_string())
}

/// The typography attributes a text paragraph and a typography object carry:
/// the shape detail and the library projection share this one list.
pub const TYPOGRAPHY_KEYS: [&str; 10] = [
    "fontFamily",
    "fontId",
    "fontSize",
    "fontWeight",
    "fontStyle",
    "lineHeight",
    "letterSpacing",
    "textAlign",
    "textTransform",
    "textDecoration",
];

/// Where a new shape goes: the named page (or the first page) plus the id of
/// its root frame. `None` when the file has no such page.
pub fn page_with_root(
    file: &Value,
    wanted: Option<&str>,
) -> Result<Option<(String, String)>, PenpotterError> {
    let entries = page_entries(file)?;
    let found = match wanted {
        Some(page_id) => entries.into_iter().find(|(id, _)| id == page_id),
        None => entries.into_iter().next(),
    };
    let Some((page_id, page)) = found else {
        return Ok(None);
    };
    let frame_id = root_frame_id(&page_id, page);
    Ok(Some((page_id, frame_id)))
}

/// The first page with its root frame.
pub fn first_page_with_root(file: &Value) -> Result<Option<(String, String)>, PenpotterError> {
    page_with_root(file, None)
}


/// The full object map of one shape (not just its reference), for verifying a
/// change by reading the file back.
pub fn find_shape_object<'a>(
    file: &'a Value,
    shape_id: &str,
) -> Result<Option<&'a Value>, PenpotterError> {
    for (_page_id, page) in page_entries(file)? {
        for (id, shape) in page_objects(page) {
            if id == shape_id {
                return Ok(Some(shape));
            }
        }
    }
    Ok(None)
}

/// `x=… y=… width=… height=…` of a shape, `?` for a missing number.
pub fn geometry_line(shape: &Value) -> String {
    let number = |key: &str| match shape.get(key).and_then(Value::as_f64) {
        Some(value) => format!("{value}"),
        None => "?".to_string(),
    };
    format!(
        "x={} y={} width={} height={}",
        number("x"),
        number("y"),
        number("width"),
        number("height")
    )
}
