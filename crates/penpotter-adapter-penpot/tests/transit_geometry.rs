//! Transit-encoded geometry scenarios: the Transit encoder, the geometry
//! change and the `penpot_set_shape_geometry` tool over a fake transport.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::files::FileRevision;
use penpotter_adapter_penpot::objects::RectBox;
use penpotter_adapter_penpot::geometry;
use penpotter_adapter_penpot::transit;
use penpotter_adapter_penpot::{BodyEncoding, PenpotConfig, PenpotRequest, PenpotResponse};
use penpotter_core::{ErrorCode, ToolDispatcher};
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "33333333-3333-4333-8333-333333333333";

fn rect(x: f64, y: f64, width: f64, height: f64) -> RectBox {
    RectBox {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn keywords_uuids_and_tags_use_the_transit_codes() {
    assert_eq!(transit::keyword("mod-obj"), json!("~:mod-obj"));
    assert_eq!(
        transit::uuid(FILE_ID),
        json!("~u11111111-1111-4111-8111-111111111111")
    );
    assert_eq!(transit::tagged("rect", json!(1)), json!(["~#rect", 1]));
    let map = transit::map(&[("type", transit::keyword("set")), ("x", json!(1.0))]);
    assert_eq!(map, json!(["^ ", "~:type", "~:set", "~:x", 1.0]));
}

#[test]
fn records_carry_the_short_penpot_tags() {
    let box_ = rect(10.0, 20.0, 30.0, 40.0);
    let selrect = transit::rect_record(box_);
    assert_eq!(selrect[0], json!("~#rect"));
    assert_eq!(transit::point_record(1.0, 2.0)[0], json!("~#point"));
    let corners = transit::corner_points(box_);
    assert_eq!(corners.as_array().map(Vec::len), Some(4));
    assert!(corners[0].to_string().contains("~#point"));
}

#[test]
fn the_geometry_change_sets_the_box_the_rect_record_and_the_points() {
    let change = geometry::transit_geometry_change(PAGE_ID, RECT_ID, rect(10.0, 20.0, 30.0, 40.0));
    let text = change.to_string();
    assert!(text.contains("~:mod-obj"), "{text}");
    assert!(text.contains(&format!("~u{RECT_ID}")), "{text}");
    for attr in ["~:x", "~:y", "~:width", "~:height", "~:selrect", "~:points"] {
        assert!(text.contains(attr), "missing {attr}: {text}");
    }
    assert!(text.contains("~#rect"), "{text}");
    assert!(text.contains("~#point"), "{text}");
}

fn file(revn: u64, box_: RectBox, rotation: f64, with_children: bool) -> Value {
    let mut objects = json!({
        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
        ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [RECT_ID] },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": box_.x, "y": box_.y, "width": box_.width, "height": box_.height,
            "rotation": rotation,
            "selrect": {
                "x": box_.x, "y": box_.y, "width": box_.width, "height": box_.height,
                "x1": box_.x, "y1": box_.y,
                "x2": box_.x + box_.width, "y2": box_.y + box_.height
            },
            "points": [
                { "x": box_.x, "y": box_.y },
                { "x": box_.x + box_.width, "y": box_.y },
                { "x": box_.x + box_.width, "y": box_.y + box_.height },
                { "x": box_.x, "y": box_.y + box_.height }
            ]
        }
    });
    if with_children {
        objects[RECT_ID]["shapes"] = json!(["child-1"]);
    }
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": objects } } }
    })
}

/// A transport that answers get-file → update-file → get-file with `after`.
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
fn set_shape_geometry_sends_a_transit_change_and_verifies_it() {
    let start = rect(10.0, 20.0, 30.0, 40.0);
    let moved = rect(50.0, 20.0, 30.0, 40.0);
    let http = sequence(file(12, start, 0.0, false), file(13, moved, 0.0, false));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_geometry",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "x": 50.0 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let out = payload(&result);
    assert_eq!(out["verified"], json!(true));
    assert_eq!(out["x"], json!(50.0));
    assert_eq!(out["y"], json!(20.0));
    assert_eq!(out["revnBefore"], json!(12));
    assert_eq!(out["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3);
    let update = &calls[1];
    assert!(update.url.ends_with("/update-file"), "{}", update.url);
    assert_eq!(update.encoding, BodyEncoding::Transit);
    assert_eq!(update.accept, BodyEncoding::Json);
    let text = update.body.to_string();
    assert!(text.contains("~#rect"), "{text}");
    assert!(text.contains("~#point"), "{text}");
    assert!(text.contains("~:selrect"), "{text}");
}

#[test]
fn an_unverified_change_is_reported_as_not_verified() {
    let start = rect(10.0, 20.0, 30.0, 40.0);
    let http = sequence(file(12, start, 0.0, false), file(13, start, 0.0, false));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_geometry",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "x": 50.0 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(false));
}

fn rejected(args: Value, file_value: Value) -> (Value, Arc<RecordingHttp>) {
    let http = Arc::new(RecordingHttp::ok(file_value));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_geometry",
        &args,
        &json!({}),
        None,
    );
    (result, http)
}

#[test]
fn set_shape_geometry_rejects_a_noop_a_bad_size_a_rotation_a_container_and_an_unknown_shape() {
    let start = rect(10.0, 20.0, 30.0, 40.0);

    let (result, http) = rejected(
        json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        file(12, start, 0.0, false),
    );
    assert!(support::text_of(&result).contains("no geometry change"));
    assert!(http
        .calls()
        .iter()
        .all(|call| call.url.ends_with("/get-file")));

    let (result, _) = rejected(
        json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "width": 0.0 }),
        file(12, start, 0.0, false),
    );
    assert!(support::text_of(&result).contains("greater than zero"));

    let (result, _) = rejected(
        json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "x": 50.0 }),
        file(12, start, 45.0, false),
    );
    assert!(support::text_of(&result).contains("rotated"));

    let (result, _) = rejected(
        json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "x": 50.0 }),
        file(12, start, 0.0, true),
    );
    assert!(support::text_of(&result).contains("children"));

    let (result, _) = rejected(
        json!({ "fileId": FILE_ID, "shapeId": "nope", "x": 50.0 }),
        file(12, start, 0.0, false),
    );
    assert!(support::text_of(&result).contains("is not in file"));

    let (result, _) = rejected(
        json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "x": 50.0, "bogus": 1 }),
        file(12, start, 0.0, false),
    );
    assert!(support::text_of(&result).contains("unknown argument bogus"));
}

#[test]
fn a_non_uuid_id_is_rejected_before_the_change_is_sent() {
    assert!(transit::is_uuid(FILE_ID));
    assert!(!transit::is_uuid("not-a-uuid"));
    assert!(!transit::is_uuid("11111111-1111-4111-8111-11111111111"));

    let http = RecordingHttp::ok(json!({}));
    let config = PenpotConfig::from_lookup(|key| {
        (key == "PENPOTTER_PENPOT_TOKEN").then(|| "tok-123".to_string())
    })
    .expect("config from lookup");
    let revision = FileRevision {
        id: FILE_ID.to_string(),
        revn: 12,
        vern: 3,
    };
    let error = penpotter_adapter_penpot::change::update_file_transit(
        &http,
        &config,
        "not-a-uuid",
        "maybe-a-session",
        &revision,
        &[json!({})],
    )
    .expect_err("a non-UUID id cannot become a ~u code");
    assert_eq!(error.code, ErrorCode::InvalidArguments);
    assert!(http.calls().is_empty(), "nothing may be sent");

    let session_error = penpotter_adapter_penpot::change::update_file_transit(
        &http,
        &config,
        FILE_ID,
        "maybe-a-session",
        &revision,
        &[json!({})],
    )
    .expect_err("a non-UUID session id cannot become a ~u code");
    assert_eq!(session_error.code, ErrorCode::InvalidArguments);
    assert!(http.calls().is_empty(), "nothing may be sent");
}
