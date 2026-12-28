//! Shape box geometry on top of the change protocol.
//!
//! Penpot stores a shape's box in several attributes that must stay in step:
//! `x`, `y`, `width`, `height`, the selection rectangle `selrect` and the four
//! corner `points`. A `mod-obj` change only sets what it names — nothing is
//! recomputed — so a move or a resize has to write all of them.
//!
//! Status: not wired into a tool yet. A JSON `mod-obj set` of `selrect` or
//! `points` is rejected by Penpot (HTTP 500, code `assertion`, "invalid shape
//! found"), because the stored geometry is typed as `Rect`/`Point` records and
//! `app.common.geom.rect/rect?` is `(instance? Rect o)` — a plain JSON map
//! never is. The scalars `x`/`y`/`width`/`height` are accepted but leave
//! `selrect` and `points` stale. The frontend sends records over transit. See
//! F-P6-1 in `memory-bank/remaining-work-plan.md` for the open options.
//!
//! Convention of an unrotated shape, read back from a live `get-file` answer:
//! `x`/`y`/`width`/`height` are the box in absolute page coordinates,
//! `transform` and `transform-inverse` stay the identity matrix at every
//! position, `points` are the corners `[top-left, top-right, bottom-right,
//! bottom-left]` and `selrect` is `{x, y, width, height, x1, y1, x2, y2}`.

use serde_json::{json, Value};

use crate::files::RectBox;
use crate::transit;

/// The stored box of a shape (`x`, `y`, `width`, `height`); `None` when the
/// object carries no numeric box.
pub fn shape_box(shape: &Value) -> Option<RectBox> {
    let number = |key: &str| shape.get(key).and_then(Value::as_f64);
    Some(RectBox {
        x: number("x")?,
        y: number("y")?,
        width: number("width")?,
        height: number("height")?,
    })
}

/// The rotation of a shape in degrees; an absent rotation counts as zero and
/// an unreadable one is `None`.
pub fn rotation_of(shape: &Value) -> Option<f64> {
    match shape.get("rotation") {
        None | Some(Value::Null) => Some(0.0),
        Some(value) => value.as_f64(),
    }
}

/// Whether a shape carries child shapes (a frame or a group), whose own
/// coordinates would not follow a move of the container.
pub fn has_children(shape: &Value) -> bool {
    shape
        .get("shapes")
        .and_then(Value::as_array)
        .is_some_and(|list| !list.is_empty())
}

/// The `set` operations that write `rect` plus the attributes derived from it:
/// the box, `selrect` and the four corner `points`. Rotation is zero, so the
/// points are the box corners in order.
pub fn geometry_operations(rect: RectBox) -> Vec<Value> {
    let RectBox { x, y, width, height } = rect;
    let set = |attr: &str, val: Value| json!({ "type": "set", "attr": attr, "val": val });
    vec![
        set("x", json!(x)),
        set("y", json!(y)),
        set("width", json!(width)),
        set("height", json!(height)),
        set(
            "selrect",
            json!({
                "x": x, "y": y, "width": width, "height": height,
                "x1": x, "y1": y, "x2": x + width, "y2": y + height
            }),
        ),
        set(
            "points",
            json!([
                { "x": x, "y": y },
                { "x": x + width, "y": y },
                { "x": x + width, "y": y + height },
                { "x": x, "y": y + height }
            ]),
        ),
    ]
}

/// The Transit-encoded `mod-obj` change that writes `rect` the way the
/// frontend does: the scalars as numbers, `selrect` as a `Rect` record and
/// `points` as four `Point` records — the only form Penpot accepts for those
/// two attributes (see the `transit` module).
pub fn transit_geometry_change(page_id: &str, shape_id: &str, rect: RectBox) -> Value {
    transit_geometry_change_with(page_id, shape_id, rect, transit::RECT_TAG, transit::POINT_TAG)
}

/// The same change with explicit record tags: the probe uses it to find the
/// tag names a deployment's Transit reader understands.
pub fn transit_geometry_change_with(
    page_id: &str,
    shape_id: &str,
    rect: RectBox,
    rect_tag: &str,
    point_tag: &str,
) -> Value {
    let set = |attr: &str, val: Value| {
        transit::map(&[
            ("type", transit::keyword("set")),
            ("attr", transit::keyword(attr)),
            ("val", val),
        ])
    };
    let operations = Value::Array(vec![
        set("x", json!(rect.x)),
        set("y", json!(rect.y)),
        set("width", json!(rect.width)),
        set("height", json!(rect.height)),
        set("selrect", transit::rect_record_with(rect, rect_tag)),
        set("points", transit::corner_points_with(rect, point_tag)),
    ]);
    transit::map(&[
        ("type", transit::keyword("mod-obj")),
        ("id", transit::uuid(shape_id)),
        ("page-id", transit::uuid(page_id)),
        ("operations", operations),
    ])
}

/// A `mod-obj` change carrying several `set` operations on one shape, applied
/// in the order given.
pub fn mod_obj_set_many(page_id: &str, shape_id: &str, operations: Vec<Value>) -> Value {
    json!({
        "type": "mod-obj",
        "id": shape_id,
        "page-id": page_id,
        "operations": operations,
    })
}

/// Whether the stored shape shows exactly `rect` — the box, `selrect` and the
/// corner `points`, all compared as floats.
pub fn geometry_matches(shape: &Value, rect: RectBox) -> bool {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let number = |value: Option<&Value>| value.and_then(Value::as_f64);
    let RectBox { x, y, width, height } = rect;

    let box_ok = shape_box(shape).is_some_and(|found| {
        close(found.x, x)
            && close(found.y, y)
            && close(found.width, width)
            && close(found.height, height)
    });

    let selrect = shape.get("selrect");
    let field = |key: &str| number(selrect.and_then(|value| value.get(key)));
    let selrect_ok = [
        (field("x"), x),
        (field("y"), y),
        (field("width"), width),
        (field("height"), height),
        (field("x1"), x),
        (field("y1"), y),
        (field("x2"), x + width),
        (field("y2"), y + height),
    ]
    .iter()
    .all(|(found, wanted)| found.is_some_and(|value| close(value, *wanted)));

    let corners = [
        (x, y),
        (x + width, y),
        (x + width, y + height),
        (x, y + height),
    ];
    let points_ok = shape
        .get("points")
        .and_then(Value::as_array)
        .is_some_and(|points| {
            points.len() == 4
                && points.iter().zip(corners).all(|(point, (px, py))| {
                    number(point.get("x")).is_some_and(|value| close(value, px))
                        && number(point.get("y")).is_some_and(|value| close(value, py))
                })
        });

    box_ok && selrect_ok && points_ok
}

/// The stored geometry of a shape as a compact JSON object.
pub fn box_value(shape: &Value) -> Value {
    json!({
        "x": shape.get("x"),
        "y": shape.get("y"),
        "width": shape.get("width"),
        "height": shape.get("height"),
        "rotation": shape.get("rotation"),
        "selrect": shape.get("selrect"),
    })
}
