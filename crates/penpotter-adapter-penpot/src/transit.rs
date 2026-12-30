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
//! `value` encodes a JSON value into that subset: object keys become kebab
//! keyword names, the keyword-typed fill/stroke enums (`stroke-alignment`,
//! `stroke-style`, `stroke-caps`) become keywords, an id-valued string that
//! is a UUID becomes a `~u` code (Penpot validates ids as UUIDs) and a string
//! starting with `~`, `^` or a backtick is escaped with a leading `~`.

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

/// Transit tag of Penpot's `Matrix` record (`app.common.geom.matrix`).
pub const MATRIX_TAG: &str = "matrix";

/// A `Matrix` record: the affine transform (a, b, c, d, e, f).
pub fn matrix_record(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Value {
    tagged(
        MATRIX_TAG,
        map(&[
            ("a", json!(a)),
            ("b", json!(b)),
            ("c", json!(c)),
            ("d", json!(d)),
            ("e", json!(e)),
            ("f", json!(f)),
        ]),
    )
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

/// Keys whose values Penpot types as keywords (enums such as `:inner`). A
/// JSON body cannot carry a keyword, so such a map has to travel in a Transit
/// body; the JSON answer spells them camelCase, the keyword is the kebab name.
const KEYWORD_KEYS: [&str; 3] = ["stroke-alignment", "stroke-style", "stroke-caps"];

/// The kebab-case name of a stored map key: `fillColor` -> `fill-color`, a key
/// that already has dashes is kept.
pub fn kebab_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for ch in key.chars() {
        if ch.is_ascii_uppercase() {
            out.push('-');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Whether a fill or stroke list carries a value Penpot types as a keyword.
pub fn needs_keyword_values(items: &[Value]) -> bool {
    items.iter().any(|item| {
        item.as_object().is_some_and(|map| {
            map.keys()
                .any(|key| KEYWORD_KEYS.contains(&kebab_key(key).as_str()))
        })
    })
}

/// A Transit string value: a leading `~`, `^` or backtick is escaped with `~`.
pub fn text(value: &str) -> Value {
    match value.chars().next() {
        Some('~') | Some('^') | Some('`') => Value::String(format!("~{value}")),
        _ => Value::String(value.to_string()),
    }
}

/// A JSON value in Transit encoding: object keys become keyword names (kebab),
/// the keyword-typed enum attributes become keywords, arrays and nested maps
/// recurse; other scalars pass through.
pub fn value(json: &Value) -> Value {
    match json {
        Value::Object(object) => {
            let entries: Vec<(String, Value)> = object
                .iter()
                .map(|(key, item)| {
                    let name = kebab_key(key);
                    let encoded = if KEYWORD_KEYS.contains(&name.as_str()) {
                        match item.as_str() {
                            Some(word) => keyword(word),
                            None => value(item),
                        }
                    } else if name == "id" || name.ends_with("-id") {
                        // An id-valued attribute (a fill image id, for example)
                        // is a UUID to Penpot's validator: a `~u` code, not a
                        // string.
                        match item.as_str() {
                            Some(word) if is_uuid(word) => uuid(word),
                            _ => value(item),
                        }
                    } else {
                        value(item)
                    };
                    (name, encoded)
                })
                .collect();
            let refs: Vec<(&str, Value)> = entries
                .iter()
                .map(|(name, item)| (name.as_str(), item.clone()))
                .collect();
            map(&refs)
        }
        Value::Array(items) => Value::Array(items.iter().map(value).collect()),
        Value::String(word) => text(word),
        other => other.clone(),
    }
}

/// A Transit-encoded `mod-obj` change whose `set` values are already encoded
/// Transit values: id-valued attributes (`parent-id`, `frame-id`, the `shapes`
/// list) need `~u` codes because Penpot validates them as UUIDs.
pub fn mod_obj_set_transit(page_id: &str, shape_id: &str, attributes: &[(&str, Value)]) -> Value {
    let operations: Vec<Value> = attributes
        .iter()
        .map(|(attr, val)| {
            map(&[
                ("type", keyword("set")),
                ("attr", keyword(attr)),
                ("val", val.clone()),
            ])
        })
        .collect();
    map(&[
        ("type", keyword("mod-obj")),
        ("id", uuid(shape_id)),
        ("page-id", uuid(page_id)),
        ("operations", Value::Array(operations)),
    ])
}

/// A UUID list as Transit values: one `~u` code per id.
pub fn uuid_list(ids: &[String]) -> Value {
    Value::Array(ids.iter().map(|id| uuid(id)).collect())
}

/// A Transit-encoded `mod-obj` change: one `set` operation per named
/// attribute, the value in Transit form.
pub fn mod_obj_set_change(page_id: &str, shape_id: &str, attributes: &[(&str, Value)]) -> Value {
    let operations: Vec<Value> = attributes
        .iter()
        .map(|(attr, val)| {
            map(&[
                ("type", keyword("set")),
                ("attr", keyword(attr)),
                ("val", value(val)),
            ])
        })
        .collect();
    map(&[
        ("type", keyword("mod-obj")),
        ("id", uuid(shape_id)),
        ("page-id", uuid(page_id)),
        ("operations", Value::Array(operations)),
    ])
}
