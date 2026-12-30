//! Shape box geometry on top of the change protocol.
//!
//! Penpot stores a shape's box in several attributes that must stay in step:
//! `x`, `y`, `width`, `height`, the selection rectangle `selrect` and the four
//! corner `points`. A `mod-obj` change only sets what it names — nothing is
//! recomputed — so a move or a resize has to write all of them.
//!
//! A JSON `mod-obj set` cannot write `selrect` or `points` (HTTP 500, code
//! `assertion`): Penpot types them as `Rect`/`Point` records (`rect?` is
//! `(instance? Rect o)`), which only a Transit body with the short tags
//! `["~#rect", ...]` and `["~#point", ...]` produces (see `crate::transit`).
//! `penpot_set_shape_geometry` sends that Transit change: one `mod-obj` with
//! the box, the `Rect` record and the four `Point` records; rotated shapes
//! are rejected because their corners follow a transform.
//!
//! Convention of an unrotated shape, read back from a live `get-file` answer:
//! `x`/`y`/`width`/`height` are the box in absolute page coordinates,
//! `transform` and `transform-inverse` stay the identity matrix at every
//! position, `points` are the corners `[top-left, top-right, bottom-right,
//! bottom-left]` and `selrect` is `{x, y, width, height, x1, y1, x2, y2}`.

use serde_json::{json, Value};

use crate::objects::RectBox;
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

/// A rotation matrix in the SVG layout Penpot stores (`x' = a·x + c·y + e`,
/// `y' = b·x + d·y + f`), rotating `rect` about the centre of its box. The
/// matrix is translation-relative: an unrotated shape carries the identity at
/// every position.
pub fn rotation_matrix(rect: RectBox, degrees: f64) -> [f64; 6] {
    let radians = degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    let (a, b, c, d) = (cos, sin, -sin, cos);
    let e = cx - a * cx - c * cy;
    let f = cy - b * cx - d * cy;
    [a, b, c, d, e, f]
}

/// The inverse of an affine matrix; `None` for a singular matrix.
pub fn inverse_matrix(matrix: [f64; 6]) -> Option<[f64; 6]> {
    let [a, b, c, d, e, f] = matrix;
    let det = a * d - b * c;
    if det.abs() < 1e-12 {
        return None;
    }
    let (ia, ib, ic, id) = (d / det, -b / det, -c / det, a / det);
    Some([ia, ib, ic, id, -(ia * e + ic * f), -(ib * e + id * f)])
}

/// The four corners of `rect` after the matrix, clockwise from top-left.
pub fn transformed_points(rect: RectBox, matrix: [f64; 6]) -> [(f64, f64); 4] {
    let [a, b, c, d, e, f] = matrix;
    let apply = |x: f64, y: f64| (a * x + c * y + e, b * x + d * y + f);
    [
        apply(rect.x, rect.y),
        apply(rect.x + rect.width, rect.y),
        apply(rect.x + rect.width, rect.y + rect.height),
        apply(rect.x, rect.y + rect.height),
    ]
}

/// The axis-aligned bounding box of four corners.
pub fn bounding_box(points: &[(f64, f64); 4]) -> RectBox {
    let minx = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let maxx = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let miny = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let maxy = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    RectBox {
        x: minx,
        y: miny,
        width: maxx - minx,
        height: maxy - miny,
    }
}

/// The Transit-encoded `mod-obj` change that writes `degrees` as the rotation
/// of the shape together with the geometry that follows it: the rotation
/// matrix about the box centre, its inverse, the rotated corners and their
/// bounding box as the selection rectangle. Penpot recomputes none of them,
/// so the change carries all of them.
pub fn rotation_change(page_id: &str, shape_id: &str, rect: RectBox, degrees: f64) -> Value {
    let set = |attr: &str, val: Value| {
        transit::map(&[
            ("type", transit::keyword("set")),
            ("attr", transit::keyword(attr)),
            ("val", val),
        ])
    };
    let matrix = rotation_matrix(rect, degrees);
    let inverse = inverse_matrix(matrix).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let corners = transformed_points(rect, matrix);
    let bounds = bounding_box(&corners);
    let points = Value::Array(
        corners
            .iter()
            .map(|(x, y)| transit::point_record(*x, *y))
            .collect(),
    );
    let matrix_record = |m: [f64; 6]| transit::matrix_record(m[0], m[1], m[2], m[3], m[4], m[5]);
    let operations = Value::Array(vec![
        set("rotation", json!(degrees)),
        set("selrect", transit::rect_record(bounds)),
        set("points", points),
        set("transform", matrix_record(matrix)),
        set("transform-inverse", matrix_record(inverse)),
    ]);
    transit::map(&[
        ("type", transit::keyword("mod-obj")),
        ("id", transit::uuid(shape_id)),
        ("page-id", transit::uuid(page_id)),
        ("operations", operations),
    ])
}

/// The six numbers of a stored matrix value; `None` when a key is missing or
/// not a number.
fn matrix_of(value: Option<&Value>) -> Option<[f64; 6]> {
    let value = value?;
    let mut out = [0.0; 6];
    for (slot, key) in out.iter_mut().zip(["a", "b", "c", "d", "e", "f"]) {
        *slot = value.get(key).and_then(Value::as_f64)?;
    }
    Some(out)
}

/// Whether the stored shape carries exactly this rotation and the geometry
/// that follows it (matrix, inverse, the corners and their bounding box).
pub fn rotation_matches(shape: &Value, rect: RectBox, degrees: f64) -> bool {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let matrix = rotation_matrix(rect, degrees);
    let Some(inverse) = inverse_matrix(matrix) else {
        return false;
    };
    let corners = transformed_points(rect, matrix);
    let bounds = bounding_box(&corners);
    let same_matrix = |found: Option<&Value>, wanted: [f64; 6]| {
        matrix_of(found).is_some_and(|found| found.iter().zip(wanted).all(|(a, b)| close(*a, b)))
    };
    let rotation_ok = shape
        .get("rotation")
        .and_then(Value::as_f64)
        .is_some_and(|found| close(found, degrees));
    let matrix_ok = same_matrix(shape.get("transform"), matrix);
    let inverse_ok = same_matrix(shape.get("transformInverse"), inverse);
    let points_ok = shape
        .get("points")
        .and_then(Value::as_array)
        .is_some_and(|points| {
            points.len() == 4
                && points.iter().zip(corners).all(|(point, (px, py))| {
                    point.get("x").and_then(Value::as_f64).is_some_and(|x| close(x, px))
                        && point.get("y").and_then(Value::as_f64).is_some_and(|y| close(y, py))
                })
        });
    let selrect = shape.get("selrect");
    let field = |key: &str| {
        selrect
            .and_then(|value| value.get(key))
            .and_then(Value::as_f64)
    };
    let selrect_ok = [
        (field("x"), bounds.x),
        (field("y"), bounds.y),
        (field("width"), bounds.width),
        (field("height"), bounds.height),
        (field("x1"), bounds.x),
        (field("y1"), bounds.y),
        (field("x2"), bounds.x + bounds.width),
        (field("y2"), bounds.y + bounds.height),
    ]
    .iter()
    .all(|(found, wanted)| found.is_some_and(|value| close(value, *wanted)));
    rotation_ok && matrix_ok && inverse_ok && points_ok && selrect_ok
}
