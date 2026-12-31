//! `penpot_move_shape` verification branches: the local index bounds and the
//! read-back of the old parent's `shapes` list.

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
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0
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

fn file(revn: u64, objects: Value) -> Value {
    json!({
        "id": FILE_ID, "revn": revn, "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": objects } } }
    })
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn move_shape_refuses_an_index_beyond_the_parent_slots() {
    let http = Arc::new(RecordingHttp::ok(file(12, objects())));
    // The frame holds one child, so only index 0 and 1 are insertion slots.
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID, "parentId": FRAME_ID, "index": 2
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("index 2"), "{text}");
    assert_eq!(http.calls().len(), 1, "one read, no write");

    // Within the same parent the moved shape itself frees no slot.
    let http = Arc::new(RecordingHttp::ok(file(12, objects())));
    let same_parent = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({
            "fileId": FILE_ID, "shapeId": CHILD_ID, "parentId": FRAME_ID, "index": 1
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&same_parent));
    assert!(
        support::text_of(&same_parent).contains("0 insertion slots"),
        "{}",
        support::text_of(&same_parent)
    );
    assert_eq!(http.calls().len(), 1, "one read, no write");
}

/// A `mov-objects` handler that reparents the shape and the new parent's list
/// but leaves the old parent's `shapes` list stale: the read-back has to
/// report `verified: false`.
#[test]
fn move_shape_reports_unverified_when_the_old_parent_keeps_the_shape() {
    let state = Arc::new(Mutex::new((12u64, objects())));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(state.0, state.1.clone()),
            });
        }
        for change in &support::changes_of(request) {
            assert_eq!(change["type"], json!("mov-objects"));
            let ids: Vec<String> = change["shapes"]
                .as_array()
                .expect("shapes")
                .iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect();
            let objects = state.1.as_object_mut().expect("objects");
            for id in &ids {
                let shape = objects.get_mut(id).expect("moved shape");
                shape["parentId"] = json!(FRAME_ID);
                shape["frameId"] = json!(FRAME_ID);
            }
            let list = objects
                .get_mut(FRAME_ID)
                .and_then(|parent| parent.get_mut("shapes"))
                .and_then(Value::as_array_mut)
                .expect("frame shapes");
            list.extend(ids.iter().map(|id| json!(id)));
        }
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "parentId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(
        payload(&result)["verified"],
        json!(false),
        "the old parent still lists the shape"
    );
}
