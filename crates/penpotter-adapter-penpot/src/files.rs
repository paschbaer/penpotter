//! Penpot file model subset and the `update-file` change protocol.
//!
//! The REST API edits files through changes (event sourcing): `get-file`
//! answers the file with its `revn`/`vern`, and `update-file` applies a vector
//! of changes against exactly that revision. This module is the pure mapping
//! half: reading the revision envelope, selecting an editable shape and
//! building the change bodies. No I/O happens here.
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
use serde_json::{json, Value};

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
fn page_entries(file: &Value) -> Result<Vec<(String, &Value)>, PenpotterError> {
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

/// Attribute inventory of the first shape of each requested type: which keys
/// a shape of that type carries, with their JSON types. Used to learn the
/// object schema an `add-obj` change has to supply, without dumping shapes.
pub fn shape_keys_lines(file: &Value, kinds: &[&str]) -> Vec<String> {
    let mut lines = Vec::new();
    let Ok(entries) = page_entries(file) else {
        return lines;
    };
    for kind in kinds {
        let found = entries.iter().find_map(|(page_id, page)| {
            page_objects(page)
                .into_iter()
                .find(|(id, shape)| {
                    id != page_id && shape.get("type").and_then(Value::as_str) == Some(*kind)
                })
                .map(|(id, shape)| (page_id.clone(), id, shape))
        });
        match found {
            Some((page_id, id, shape)) => lines.push(format!(
                "  {kind} {id} on page {page_id}: {}",
                keys_line(shape, 80)
            )),
            None => lines.push(format!("  {kind}: no such shape in this file")),
        }
    }
    lines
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

/// An `add-obj` change: create one object on a page inside a frame. The
/// object map carries the complete new shape, including its own `id`,
/// `frame-id` and `parent-id`.
pub fn add_obj(id: &str, page_id: &str, frame_id: &str, obj: Value) -> Value {
    json!({
        "type": "add-obj",
        "id": id,
        "page-id": page_id,
        "frame-id": frame_id,
        "obj": obj,
    })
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

/// Typed key inventory of a JSON object, e.g.
/// `id:string name:string revn:number data:object pages:array(3)` — used to
/// diagnose an unexpected `get-file` answer shape without dumping the body.
fn describe_object(value: &Value) -> String {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, item)| format!("{key}:{}", describe_type(item)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => describe_type(value),
    }
}

fn describe_type(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "bool".to_string(),
        Value::Number(_) => "number".to_string(),
        Value::String(_) => "string".to_string(),
        Value::Array(list) => format!("array({})", list.len()),
        Value::Object(map) => format!("object({})", map.len()),
    }
}

/// Diagnostic lines for an unexpected `get-file` answer: the typed key
/// inventory of the top level, of `data`, and of the first page (if any).
pub fn describe_file(file: &Value) -> Vec<String> {
    let mut out = vec![format!("  top-level: {}", describe_object(file))];
    let Some(data) = file.get("data") else {
        return out;
    };
    out.push(format!("  data: {}", describe_object(data)));
    if let Some(first) = data
        .get("pages")
        .and_then(Value::as_array)
        .and_then(|list| list.first())
    {
        out.push(format!("  data.pages[0]: {}", describe_object(first)));
    }
    if let Some(first) = data
        .get("pages-index")
        .and_then(Value::as_object)
        .and_then(|map| map.values().next())
    {
        out.push(format!("  data.pages-index[*]: {}", describe_object(first)));
    }
    out
}

/// Short type summary of a JSON value (`object(4)`, `array(5)`, `string(36)`).
pub fn describe(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "bool".to_string(),
        Value::Number(_) => "number".to_string(),
        Value::String(text) => format!("string({})", text.chars().count()),
        Value::Array(items) => format!("array({})", items.len()),
        Value::Object(map) => format!("object({})", map.len()),
    }
}

/// `key:type` list of an object (or of an array's first items), bounded.
pub fn keys_line(value: &Value, limit: usize) -> String {
    match value {
        Value::Object(map) => map
            .iter()
            .take(limit)
            .map(|(key, item)| format!("{key}:{}", describe(item)))
            .collect::<Vec<_>>()
            .join(" "),
        Value::Array(items) => items
            .iter()
            .take(limit)
            .map(describe)
            .collect::<Vec<_>>()
            .join(" "),
        other => describe(other),
    }
}

/// Structure inventory of a `get-file` answer: which keys exist, of which
/// type, and where the pages and their objects actually live. Used when a
/// deployment's answer shape differs from the one the parser expects.
pub fn inspect_lines(file: &Value) -> Vec<String> {
    let mut lines = vec![format!("top-level: {}", keys_line(file, 40))];
    let Some(data) = file.get("data") else {
        lines.push("no `data` object".to_string());
        return lines;
    };
    lines.push(format!("data: {}", keys_line(data, 40)));
    if let Some(map) = data.as_object() {
        for (key, value) in map {
            match value {
                Value::Array(items) => {
                    let first = items
                        .first()
                        .map(describe)
                        .unwrap_or_else(|| "empty".to_string());
                    let preview = items
                        .first()
                        .filter(|item| item.is_string())
                        .and_then(Value::as_str)
                        .map(|text| format!(" = {text:?}"))
                        .unwrap_or_default();
                    lines.push(format!(
                        "data.{key}: {} first={first}{preview}",
                        describe(value)
                    ));
                    if let Some(Value::Object(first_map)) = items.first() {
                        lines.push(format!("  data.{key}[0]: {}", keys_line(&Value::Object(first_map.clone()), 40)));
                    }
                }
                Value::Object(inner) => {
                    lines.push(format!("data.{key}: {}", describe(value)));
                    if let Some((first_key, first_value)) = inner.iter().next() {
                        lines.push(format!(
                            "  first key={first_key} value: {}",
                            keys_line(first_value, 40)
                        ));
                    }
                }
                other => lines.push(format!("data.{key}: {}", describe(other))),
            }
        }
    }
    lines
}
