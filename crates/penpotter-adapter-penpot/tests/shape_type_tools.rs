//! Shape type creation scenarios (Design Model / Change Protocol context):
//! `penpot_create_frame` and `penpot_create_ellipse`.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const OTHER_PAGE_ID: &str = "33333333-3333-4333-8333-333333333333";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "44444444-4444-4444-8444-444444444444";
const OTHER_ROOT_ID: &str = "55555555-5555-4555-8555-555555555555";

fn objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "x": 0, "y": 0, "width": 800, "height": 600, "shapes": [RECT_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0
        }
    })
}

fn stateful() -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
    let state = Arc::new(Mutex::new((12u64, objects())));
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
                    "data": { "pagesIndex": {
                        PAGE_ID: { "name": "Page 1", "objects": state.1 },
                        OTHER_PAGE_ID: { "name": "Page 2", "objects": {
                            OTHER_ROOT_ID: {
                                "id": OTHER_ROOT_ID, "type": "frame", "name": "Other Root",
                                "x": 0, "y": 0, "width": 100, "height": 100, "shapes": []
                            }
                        } }
                    } }
                }),
            });
        }
        for change in request.body["changes"].as_array().expect("changes array") {
            assert_eq!(change["type"], json!("add-obj"));
            let id = change["id"].as_str().expect("shape id").to_string();
            let object = change["obj"].clone();
            state
                .1
                .as_object_mut()
                .expect("objects")
                .insert(id, object);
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
fn create_frame_sends_add_obj_with_type_frame_and_verifies_it() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_frame",
        &json!({
            "fileId": FILE_ID, "name": "Card",
            "x": 10.0, "y": 20.0, "width": 200.0, "height": 100.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["pageId"], json!(PAGE_ID));
    assert_eq!(payload["frameId"], json!(ROOT_ID));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> add-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("add-obj"));
    assert_eq!(change["page-id"], json!(PAGE_ID));
    assert_eq!(change["frame-id"], json!(ROOT_ID));
    assert_eq!(change["obj"]["type"], json!("frame"));
    assert_eq!(change["obj"]["shapes"], json!([]));
    assert_eq!(change["obj"]["width"], json!(200.0));
}

#[test]
fn create_ellipse_sends_add_obj_with_type_circle_and_verifies_it() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_ellipse",
        &json!({
            "fileId": FILE_ID, "name": "Dot",
            "x": 5.0, "y": 6.0, "width": 20.0, "height": 30.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    let change = &http.calls()[1].body["changes"][0];
    assert_eq!(change["obj"]["type"], json!("circle"));
    assert_eq!(payload["type"], json!("circle"));
    assert_eq!(change["obj"]["name"], json!("Dot"));
    assert_eq!(change["obj"]["height"], json!(30.0));
}

#[test]
fn create_shape_tool_rejects_a_non_positive_size_without_a_request() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_ellipse",
        &json!({
            "fileId": FILE_ID, "name": "Dot",
            "x": 5.0, "y": 6.0, "width": 20.0, "height": 0.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("greater than zero"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty());
}

#[test]
fn create_frame_refuses_a_parent_that_is_not_a_frame_or_on_another_page() {
    let (_state, http) = stateful();
    let not_a_frame = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_frame",
        &json!({
            "fileId": FILE_ID, "frameId": RECT_ID, "name": "Card",
            "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&not_a_frame));
    assert!(
        support::text_of(&not_a_frame).contains("is not a frame"),
        "{}",
        support::text_of(&not_a_frame)
    );

    let other_page = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_frame",
        &json!({
            "fileId": FILE_ID, "pageId": PAGE_ID, "frameId": OTHER_ROOT_ID,
            "name": "Card", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&other_page));
    assert!(
        support::text_of(&other_page).contains("is not on page"),
        "{}",
        support::text_of(&other_page)
    );
    assert!(
        http.calls().iter().all(|call| call.url.ends_with("/get-file")),
        "two reads, no write"
    );
}

#[test]
fn create_frame_rejects_an_undeclared_argument_without_a_request() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_frame",
        &json!({
            "fileId": FILE_ID, "name": "Card",
            "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0,
            "notInTheSchema": 1
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("unknown argument"));
    assert!(http.calls().is_empty());
}
