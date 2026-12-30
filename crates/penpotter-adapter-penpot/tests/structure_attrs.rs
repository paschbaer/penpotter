//! Structural and attribute write scenarios (Change Protocol / Design Editing
//! context): `penpot_duplicate_shape` and `penpot_set_shape_attr`.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "33333333-3333-4333-8333-333333333333";
const FRAME_ID: &str = "44444444-4444-4444-8444-444444444444";
const CHILD_ID: &str = "55555555-5555-4555-8555-555555555555";

fn objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "shapes": [RECT_ID, FRAME_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
            "opacity": 1
        },
        FRAME_ID: {
            "id": FRAME_ID, "type": "frame", "name": "Card",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "shapes": [CHILD_ID]
        },
        CHILD_ID: {
            "id": CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": FRAME_ID, "frameId": FRAME_ID,
            "x": 5, "y": 5, "width": 10, "height": 10, "rotation": 0
        }
    })
}

fn stateful() -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
    stateful_with(objects())
}

fn stateful_with(objects: Value) -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
    let state = Arc::new(Mutex::new((12u64, objects)));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: json!({
                    "id": FILE_ID,
                    "revn": state.0,
                    "vern": 3,
                    "data": { "pagesIndex": { PAGE_ID: {
                        "name": "Page 1", "objects": state.1
                    } } }
                }),
            });
        }
        for change in request.body["changes"].as_array().expect("changes array") {
            match change["type"].as_str() {
                Some("mod-obj") => {
                    let id = change["id"].as_str().expect("shape id");
                    let shape = state.1.get_mut(id).expect("stored shape");
                    for op in change["operations"].as_array().expect("operations") {
                        shape[op["attr"].as_str().expect("attr")] = op["val"].clone();
                    }
                }
                Some("add-obj") => {
                    let id = change["id"].as_str().expect("shape id").to_string();
                    let object = change["obj"].clone();
                    state
                        .1
                        .as_object_mut()
                        .expect("objects")
                        .insert(id, object);
                }
                other => panic!("unexpected change {other:?}"),
            }
        }
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));
    (state, http)
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn duplicate_shape_copies_a_leaf_with_a_fresh_id_and_verifies_it() {
    let (state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["name"], json!("Rectangle copy"));
    assert_eq!(payload["sourceShapeId"], json!(RECT_ID));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));
    let copy_id = payload["shapeId"].as_str().expect("copy id").to_string();
    assert_ne!(copy_id, RECT_ID);

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> add-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("add-obj"));
    assert_eq!(change["id"], json!(copy_id));
    assert_eq!(change["frame-id"], json!(ROOT_ID));
    assert_eq!(change["obj"]["x"], json!(10));
    assert_eq!(change["obj"]["parentId"], json!(ROOT_ID));

    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[copy_id]["name"], json!("Rectangle copy"));
    assert_eq!(stored[RECT_ID]["name"], json!("Rectangle"), "the source stays");
}

#[test]
fn duplicate_shape_accepts_an_explicit_name() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "name": "Copy 2" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["name"], json!("Copy 2"));
}

#[test]
fn duplicate_shape_refuses_a_shape_with_children() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("children"), "{text}");
    assert_eq!(http.calls().len(), 1, "one read, no write");
}

#[test]
fn duplicate_shape_refuses_a_shape_the_file_does_not_contain() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": "not-a-shape" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("is not in file"));
    assert_eq!(http.calls().len(), 1);
}

#[test]
fn set_shape_attr_writes_one_attribute_and_verifies_it() {
    let (state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_attr",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "attr": "opacity", "value": 0.5 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["attr"], json!("opacity"));
    assert_eq!(payload["value"], json!(0.5));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> mod-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("mod-obj"));
    assert_eq!(change["id"], json!(RECT_ID));
    assert_eq!(change["page-id"], json!(PAGE_ID));
    assert_eq!(change["operations"][0]["attr"], json!("opacity"));
    assert_eq!(change["operations"][0]["val"], json!(0.5));

    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[RECT_ID]["opacity"], json!(0.5));
}

#[test]
fn set_shape_attr_refuses_identity_and_record_typed_attributes() {
    let (_state, http) = stateful();
    for attr in ["id", "type", "pageId", "shapes", "selrect", "points"] {
        let result = support::dispatcher(Arc::clone(&http)).call(
            "penpot_set_shape_attr",
            &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "attr": attr, "value": "x" }),
            &json!({}),
            None,
        );
        assert!(support::is_error(&result), "attr {attr} must be refused");
        let text = support::text_of(&result);
        assert!(text.contains("contract.invalid_arguments"), "{attr}: {text}");
        assert!(text.contains(attr), "{attr}: {text}");
    }
    assert!(http.calls().is_empty(), "no request for a refused attribute");
}

#[test]
fn set_shape_attr_requires_a_value_and_rejects_an_undeclared_argument() {
    let (_state, http) = stateful();
    let missing = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_attr",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "attr": "opacity" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&missing));
    assert!(support::text_of(&missing).contains("missing required argument value"));

    let extra = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_attr",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID, "attr": "opacity", "value": 0.5,
            "notInTheSchema": 1
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&extra));
    assert!(support::text_of(&extra).contains("unknown argument"));
    assert!(http.calls().is_empty());
}

#[test]
fn shape_tools_refuse_the_page_root_frame() {
    let (_state, http) = stateful();
    let attr = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_attr",
        &json!({ "fileId": FILE_ID, "shapeId": ROOT_ID, "attr": "opacity", "value": 0.5 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&attr));
    assert!(
        support::text_of(&attr).contains("root frame"),
        "{}",
        support::text_of(&attr)
    );

    let duplicate = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": ROOT_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&duplicate));
    assert!(
        support::text_of(&duplicate).contains("root frame"),
        "{}",
        support::text_of(&duplicate)
    );
    assert!(
        http.calls().iter().all(|call| call.url.ends_with("/get-file")),
        "two reads, no write"
    );
}

const ROOT_FALLBACK_ID: &str = "99999999-9999-4999-8999-999999999999";

#[test]
fn set_shape_attr_refuses_a_root_frame_found_by_the_first_frame_fallback() {
    // No nil-UUID frame and no frame keyed by the page id: the root frame is
    // the page's first frame, which the guard must refuse too.
    let objects = json!({
        ROOT_FALLBACK_ID: {
            "id": ROOT_FALLBACK_ID, "type": "frame", "name": "Root",
            "shapes": [RECT_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Leaf",
            "pageId": PAGE_ID, "parentId": ROOT_FALLBACK_ID, "frameId": ROOT_FALLBACK_ID,
            "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
        }
    });
    let (_state, http) = stateful_with(objects);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_attr",
        &json!({
            "fileId": FILE_ID, "shapeId": ROOT_FALLBACK_ID, "attr": "opacity", "value": 0.5
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("root frame"),
        "{}",
        support::text_of(&result)
    );
    assert_eq!(http.calls().len(), 1, "one read, no write");
}
