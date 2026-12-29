//! Minimal Transit-JSON encoding for the Penpot change protocol.
//!
//! Penpot's frontend talks Transit (`application/transit+json`): keywords,
//! UUIDs and the geometry records travel as tagged values. That is the only
//! way a `mod-obj` change accepts `selrect` and `points`: the malli schema
//! checks `app.common.geom.rect/rect?` = `(instance? Rect o)` and a plain JSON
//! map never is one (F-P6-1).
//!
//! Only the subset the change protocol needs is produced, as a JSON tree the
//! transport serializes verbatim:
//!
//! - keywords as `"~:name"`, UUIDs as `"~u<uuid>"`;
//! - tagged values as `["~#tag", rep]`;
//! - maps in the array form `["^ ", key, value, ...]` with keyword keys.
//!
//! Only keywords, UUIDs, numbers and records are emitted today. A plain
//! string value would have to be escaped with a leading `~` when it starts
//! with `~`, `^` or a backtick — the helper was dropped with the first
//! implementation because no change carries one.

use serde_json::{json, Value};

use crate::objects::RectBox;

/// Transit tag of Penpot's `Rect` record (`app.common.geom.rect`).
pub const RECT_TAG: &str = "rect";
/// Transit tag of Penpot's `Point` record (`app.common.geom.point`).
pub const POINT_TAG: &str = "point";

/// A Clojure keyword.
pub fn keyword(name: &str) -> Value {
    Value::String(format!("~:{name}"))
}

/// A `java.util.UUID` value. The caller must pass a [`is_uuid`]-shaped id:
/// Penpot rejects a `~u` code that is not a UUID.
pub fn uuid(id: &str) -> Value {
    Value::String(format!("~u{id}"))
}

/// Whether `id` is a hyphenated UUID (8-4-4-4-12 hex digits) — the only shape
/// Penpot's `::sm/uuid` accepts and a `~u` Transit code can carry.
pub fn is_uuid(id: &str) -> bool {
    const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() == GROUPS.len()
        && parts
            .iter()
            .zip(GROUPS)
            .all(|(part, len)| part.len() == len && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A tagged value: `["~#tag", rep]`.
pub fn tagged(tag: &str, rep: Value) -> Value {
    json!([format!("~#{tag}"), rep])
}

/// A Clojure map with keyword keys, in the array form `["^ ", k, v, ...]`.
pub fn map(entries: &[(&str, Value)]) -> Value {
    let mut parts = vec![Value::String("^ ".to_string())];
    for (key, value) in entries {
        parts.push(keyword(key));
        parts.push(value.clone());
    }
    Value::Array(parts)
}

/// A `Rect` record under the given tag: the geometry Penpot expects in a
/// shape's `selrect`.
pub fn rect_record_with(rect: RectBox, tag: &str) -> Value {
    let RectBox { x, y, width, height } = rect;
    tagged(
        tag,
        map(&[
            ("x", json!(x)),
            ("y", json!(y)),
            ("width", json!(width)),
            ("height", json!(height)),
            ("x1", json!(x)),
            ("y1", json!(y)),
            ("x2", json!(x + width)),
            ("y2", json!(y + height)),
        ]),
    )
}

/// A `Rect` record under the Penpot tag.
pub fn rect_record(rect: RectBox) -> Value {
    rect_record_with(rect, RECT_TAG)
}

/// A `Point` record under the given tag.
pub fn point_record_with(x: f64, y: f64, tag: &str) -> Value {
    tagged(tag, map(&[("x", json!(x)), ("y", json!(y))]))
}

/// A `Point` record under the Penpot tag.
pub fn point_record(x: f64, y: f64) -> Value {
    point_record_with(x, y, POINT_TAG)
}

/// The four corners of an unrotated box, clockwise from the top-left corner.
pub fn corner_points_with(rect: RectBox, tag: &str) -> Value {
    let RectBox { x, y, width, height } = rect;
    Value::Array(vec![
        point_record_with(x, y, tag),
        point_record_with(x + width, y, tag),
        point_record_with(x + width, y + height, tag),
        point_record_with(x, y + height, tag),
    ])
}

/// The four corners of an unrotated box under the Penpot point tag.
pub fn corner_points(rect: RectBox) -> Value {
    corner_points_with(rect, POINT_TAG)
}

/// The `update-file` body in Transit encoding: keyword keys, the file and
/// session as UUIDs, the revision numbers as numbers and the changes verbatim.
pub fn update_file_body(
    file_id: &str,
    session_id: &str,
    revn: u64,
    vern: u64,
    changes: &[Value],
) -> Value {
    map(&[
        ("id", uuid(file_id)),
        ("session-id", uuid(session_id)),
        ("revn", json!(revn)),
        ("vern", json!(vern)),
        ("changes", Value::Array(changes.to_vec())),
    ])
}
