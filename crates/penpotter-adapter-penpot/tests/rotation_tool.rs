//! Rotation write scenarios: `penpot_set_shape_rotation` sends the rotation
//! together with the geometry Penpot stores for it — the normalized angle, the
//! relative rotation matrix (`e = f = 0`) and its inverse, the rotated corners
//! about the box centre and the shape's own box as `selrect` — in one Transit
//! change and verifies the stored shape by read-back.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{BodyEncoding, PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "33333333-3333-4333-8333-333333333333";

/// The box of the test shape: x 10, y 20, 100 wide, 50 high, centre (60, 45).
const BOX: (f64, f64, f64, f64) = (10.0, 20.0, 100.0, 50.0);

/// The independent oracle of a rotation, following Penpot's own transform
/// pipeline (`apply-transform` / `calculate-selrect` / `calculate-transform`):
/// the corners rotate clockwise (screen coordinates) about the box centre,
/// the stored `transform` is the relative rotation matrix (`e = f = 0`) that
/// the renderer applies around the shape centre, and `selrect` stays the
/// shape's own box (its unrotated size around the same centre).
/// The six entries of a matrix and the four entries of a box (x, y, width,
/// height) — the shape of the oracle's answer.
type Matrix = (f64, f64, f64, f64, f64, f64);
type Bounds = (f64, f64, f64, f64);

fn oracle(degrees: f64) -> ([(f64, f64); 4], Matrix, Bounds) {
    let (x, y, w, h) = BOX;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let radians = degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    let apply = |px: f64, py: f64| {
        let (dx, dy) = (px - cx, py - cy);
        (cx + cos * dx - sin * dy, cy + sin * dx + cos * dy)
    };
    let corners = [
        apply(x, y),
        apply(x + w, y),
        apply(x + w, y + h),
        apply(x, y + h),
    ];
    (corners, (cos, sin, -sin, cos, 0.0, 0.0), BOX)
}

fn object(degrees: f64) -> Value {
    let (x, y, w, h) = BOX;
    let (corners, matrix, bounds) = oracle(degrees);
    let (ia, ib, ic, id, ie, if_) = {
        // the inverse is derived from the oracle matrix
        let (a, b, c, d, e, f) = matrix;
        let det = a * d - b * c;
        let (ia, ib, ic, id) = (d / det, -b / det, -c / det, a / det);
        (ia, ib, ic, id, -(ia * e + ic * f), -(ib * e + id * f))
    };
    let points: Vec<Value> = corners
        .iter()
        .map(|(px, py)| json!({ "x": px, "y": py }))
        .collect();
    json!({
        "id": RECT_ID, "type": "rect", "name": "Rectangle",
        "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
        "x": x, "y": y, "width": w, "height": h,
        "rotation": degrees.rem_euclid(360.0),
        "selrect": {
            "x": bounds.0, "y": bounds.1, "width": bounds.2, "height": bounds.3,
            "x1": bounds.0, "y1": bounds.1,
            "x2": bounds.0 + bounds.2, "y2": bounds.1 + bounds.3
        },
        "points": points,
        "transform": { "a": matrix.0, "b": matrix.1, "c": matrix.2, "d": matrix.3, "e": matrix.4, "f": matrix.5 },
        "transformInverse": { "a": ia, "b": ib, "c": ic, "d": id, "e": ie, "f": if_ }
    })
}

fn file(revn: u64, shape: Value) -> Value {
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": {
            PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
            ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [RECT_ID] },
            RECT_ID: shape
        } } } }
    })
}

fn sequence(before: Value, after: Value) -> Arc<RecordingHttp> {
    let counter = Arc::new(Mutex::new(0usize));
    Arc::new(RecordingHttp::new(move |_: &PenpotRequest| {
        let mut seen = counter.lock().expect("counter");
        *seen += 1;
        let body = match *seen {
            1 => before.clone(),
            2 => json!({ "revn": 13 }),
            _ => after.clone(),
        };
        Ok(PenpotResponse { status: 200, body })
    }))
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn set_shape_rotation_sends_one_transit_change_and_verifies() {
    let http = sequence(file(12, object(0.0)), file(13, object(90.0)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_rotation",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "rotation": 90.0 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
    assert_eq!(payload(&result)["rotation"], json!(90.0));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> mod-obj -> read");
    assert_eq!(calls[1].encoding, BodyEncoding::Transit);
    let text = calls[1].body.to_string();
    for attr in [
        "~:rotation",
        "~:selrect",
        "~:points",
        "~:transform",
        "~:transform-inverse",
    ] {
        assert!(text.contains(attr), "missing {attr}: {text}");
    }
    assert!(text.contains("~#matrix"), "{text}");
    assert!(text.contains("~#rect"), "{text}");
    assert!(text.contains("~#point"), "{text}");
}

#[test]
fn set_shape_rotation_reports_unverified_when_the_stored_shape_differs() {
    let http = sequence(file(12, object(0.0)), file(13, object(45.0)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_rotation",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "rotation": 90.0 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(false));
}

#[test]
fn set_shape_rotation_refuses_the_root_frame_without_a_write() {
    let http = sequence(file(12, object(0.0)), file(13, object(0.0)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_rotation",
        &json!({ "fileId": FILE_ID, "shapeId": ROOT_ID, "rotation": 90.0 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("root frame"),
        "{}",
        support::text_of(&result)
    );
    assert_eq!(http.calls().len(), 1, "only the read, no write");
}

#[test]
fn set_shape_rotation_rejects_an_undeclared_argument_without_a_request() {
    let http = sequence(file(12, object(0.0)), file(13, object(0.0)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_rotation",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "rotation": 90.0, "extra": 1 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("unknown argument"));
    assert!(http.calls().is_empty());
}
#[test]
fn set_shape_rotation_refuses_a_container_with_children() {
    let mut container = object(0.0);
    container["shapes"] = json!(["99999999-9999-4999-8999-999999999999"]);
    let http = sequence(file(12, container), file(13, object(0.0)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_rotation",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "rotation": 45.0 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("children"),
        "{}",
        support::text_of(&result)
    );
    assert_eq!(http.calls().len(), 1, "only the read, no write");
}

#[test]
fn set_shape_rotation_normalizes_a_negative_angle_like_penpot() {
    let stored = object(-30.0);
    assert_eq!(stored["rotation"], json!(330.0), "Penpot stores (mod rotation 360)");
    let http = sequence(file(12, object(0.0)), file(13, object(-30.0)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_rotation",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "rotation": -30.0 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let answer = payload(&result);
    assert_eq!(answer["verified"], json!(true));
    assert_eq!(
        answer["rotation"],
        json!(330.0),
        "the answer reports the stored (normalized) angle"
    );

    // The sent change carries the normalized angle and the relative matrix.
    let decoded = support::transit_to_json(&http.calls()[1].body);
    let operations = decoded["changes"][0]["operations"]
        .as_array()
        .expect("operations");
    let set_value = |attr: &str| {
        operations
            .iter()
            .find(|op| op["attr"] == json!(attr))
            .unwrap_or_else(|| panic!("missing set {attr}"))
            ["val"]
            .clone()
    };
    assert_eq!(set_value("rotation"), json!(330.0));
    let matrix = &set_value("transform");
    assert_eq!(matrix["e"], json!(0.0), "relative matrix: {matrix}");
    assert_eq!(matrix["f"], json!(0.0), "relative matrix: {matrix}");
    assert_eq!(set_value("selrect")["x"], json!(10.0));
    assert_eq!(set_value("selrect")["width"], json!(100.0));
}
