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
/// A component copy: its root is an instance head (`componentId` +
/// `componentRoot` + `shapeRef`), its child carries `shapeRef` only; the main
/// instance is a frame with `componentId` + `mainInstance` (proved live
/// 2026-12-31 on the scratch file).
const COPY_ID: &str = "66666666-6666-4666-8666-666666666666";
const COPY_CHILD_ID: &str = "77777777-7777-4777-8777-777777777777";
const MAIN_ID: &str = "88888888-8888-4888-8888-888888888888";
const COMPONENT_ID: &str = "99999999-9999-4999-8999-999999999999";

fn objects_with_component() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "shapes": [RECT_ID, FRAME_ID, COPY_ID, MAIN_ID]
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
        },
        COPY_ID: {
            "id": COPY_ID, "type": "frame", "name": "Card copy",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 200, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true, "shapeRef": MAIN_ID,
            "shapes": [COPY_CHILD_ID]
        },
        COPY_CHILD_ID: {
            "id": COPY_CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": COPY_ID, "frameId": COPY_ID,
            "x": 5, "y": 5, "width": 10, "height": 10, "rotation": 0,
            "shapeRef": CHILD_ID
        },
        MAIN_ID: {
            "id": MAIN_ID, "type": "frame", "name": "Card",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 400, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true, "mainInstance": true, "shapes": []
        }
    })
}

fn refusal(http: &Arc<RecordingHttp>, shape_id: &str, parent_id: &str) -> String {
    let result = support::dispatcher(Arc::clone(http)).call(
        "penpot_move_shape",
        &json!({ "fileId": FILE_ID, "shapeId": shape_id, "parentId": parent_id }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(http.calls().len(), 1, "one read, no write");
    support::text_of(&result)
}

/// Penpot's `valid-move?` gate silently skips a move whose origin or target
/// parent is inside a component copy; the tool refuses it before any request.
#[test]
fn move_shape_refuses_a_move_inside_or_into_a_component_copy() {
    let text = refusal(
        &Arc::new(RecordingHttp::ok(file(12, objects_with_component()))),
        COPY_CHILD_ID,
        FRAME_ID,
    );
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(
        text.contains(&format!("shape {COPY_CHILD_ID} is inside a component copy")),
        "{text}"
    );

    let text = refusal(
        &Arc::new(RecordingHttp::ok(file(12, objects_with_component()))),
        RECT_ID,
        COPY_ID,
    );
    assert!(
        text.contains(&format!("parent {COPY_ID} is inside a component copy")),
        "{text}"
    );
}

/// Moving a copy of a component under that component's main instance would
/// nest the component inside itself; Penpot ignores such a move silently.
#[test]
fn move_shape_refuses_a_component_nesting_loop() {
    let text = refusal(
        &Arc::new(RecordingHttp::ok(file(12, objects_with_component()))),
        COPY_ID,
        MAIN_ID,
    );
    assert!(text.contains("nest a component inside itself"), "{text}");
}

/// A `mov-objects` handler that reparents the shapes and updates both child
/// lists, so the read-back can report `verified: true`.
fn mover() -> Arc<RecordingHttp> {
    let state = Arc::new(Mutex::new((12u64, objects_with_component())));
    let responder_state = Arc::clone(&state);
    Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(state.0, state.1.clone()),
            });
        }
        for change in &support::changes_of(request) {
            assert_eq!(change["type"], json!("mov-objects"));
            let parent_id = change["parent-id"].as_str().expect("parent id").to_string();
            let ids: Vec<String> = change["shapes"]
                .as_array()
                .expect("shapes")
                .iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect();
            let objects = state.1.as_object_mut().expect("objects");
            for id in &ids {
                let old = objects[id]
                    .get("parentId")
                    .and_then(Value::as_str)
                    .expect("old parent")
                    .to_string();
                if let Some(list) = objects
                    .get_mut(&old)
                    .and_then(|parent| parent.get_mut("shapes"))
                    .and_then(Value::as_array_mut)
                {
                    list.retain(|child| child.as_str() != Some(id.as_str()));
                }
                let shape = objects.get_mut(id).expect("moved shape");
                shape["parentId"] = json!(parent_id);
                shape["frameId"] = json!(parent_id);
            }
            let list = objects
                .get_mut(&parent_id)
                .and_then(|parent| parent.get_mut("shapes"))
                .and_then(Value::as_array_mut)
                .expect("parent shapes");
            list.extend(ids.iter().map(|id| json!(id)));
        }
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }))
}

/// An instance root moved between two plain frames is a legal move (no copy
/// boundary is crossed) and is verified like any other move.
#[test]
fn move_shape_moves_a_component_instance_between_plain_frames() {
    let http = mover();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({ "fileId": FILE_ID, "shapeId": COPY_ID, "parentId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
    assert_eq!(payload(&result)["previousParentId"], json!(ROOT_ID));
    assert_eq!(http.calls().len(), 3, "read -> mov-objects -> read");
}

/// A plain shape may move into a component main (that is editing the main)
/// and the main itself may move between plain parents: neither crosses a copy
/// boundary.
#[test]
fn move_shape_allows_a_plain_shape_into_a_main_and_the_main_between_frames() {
    let http = mover();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "parentId": MAIN_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));

    let http = mover();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({ "fileId": FILE_ID, "shapeId": MAIN_ID, "parentId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
}

/// A `parentId` cycle (writable through `penpot_set_shape_attr`) must end the
/// ancestor walk instead of looping forever.
#[test]
fn move_shape_terminates_on_a_parent_id_cycle() {
    let mut objects = objects_with_component();
    objects[FRAME_ID]["parentId"] = json!(CHILD_ID);
    objects[CHILD_ID]["parentId"] = json!(FRAME_ID);
    let http = Arc::new(RecordingHttp::ok(file(12, objects)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_move_shape",
        &json!({ "fileId": FILE_ID, "shapeId": COPY_ID, "parentId": FRAME_ID }),
        &json!({}),
        None,
    );
    // The read-only fake never applies the change, so the read-back reports
    // verified false — what matters is that the call returns.
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(false));
    assert_eq!(http.calls().len(), 3, "read -> mov-objects -> read");
}
