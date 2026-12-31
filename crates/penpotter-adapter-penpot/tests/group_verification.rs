//! `penpot_create_group` verification: the old parent's `shapes` list has to
//! lose the grouped children, or the read-back reports `verified: false`.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "44444444-4444-4444-8444-444444444444";
const OTHER_ID: &str = "55555555-5555-4555-8555-555555555555";

fn objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "x": 0, "y": 0, "width": 800, "height": 600, "shapes": [RECT_ID, OTHER_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
            "selrect": { "x": 10, "y": 20, "width": 30, "height": 40,
                         "x1": 10, "y1": 20, "x2": 40, "y2": 60 }
        },
        OTHER_ID: {
            "id": OTHER_ID, "type": "rect", "name": "Second",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 100, "y": 50, "width": 20, "height": 10, "rotation": 0,
            "selrect": { "x": 100, "y": 50, "width": 20, "height": 10,
                         "x1": 100, "y1": 50, "x2": 120, "y2": 60 }
        }
    })
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn create_group_reports_unverified_when_the_old_parent_keeps_the_children() {
    let state = Arc::new(Mutex::new((12u64, objects())));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: json!({
                    "id": FILE_ID, "revn": state.0, "vern": 3,
                    "data": { "pagesIndex": { PAGE_ID: {
                        "name": "Page 1", "objects": state.1
                    } } }
                }),
            });
        }
        for change in &support::changes_of(request) {
            match change["type"].as_str() {
                Some("add-obj") => {
                    let id = change["id"].as_str().expect("shape id").to_string();
                    let mut object = change["obj"].clone();
                    object["id"] = json!(id);
                    let objects = state.1.as_object_mut().expect("objects");
                    objects.insert(id.clone(), object);
                    let list = objects
                        .get_mut(ROOT_ID)
                        .and_then(|parent| parent.get_mut("shapes"))
                        .and_then(Value::as_array_mut)
                        .expect("root shapes");
                    list.push(json!(id));
                }
                Some("mov-objects") => {
                    let parent_id = change["parent-id"].as_str().expect("parent id").to_string();
                    let ids: Vec<String> = change["shapes"]
                        .as_array()
                        .expect("shapes")
                        .iter()
                        .filter_map(|id| id.as_str().map(str::to_string))
                        .collect();
                    let objects = state.1.as_object_mut().expect("objects");
                    for id in &ids {
                        let shape = objects.get_mut(id).expect("moved shape");
                        shape["parentId"] = json!(parent_id);
                    }
                    objects.get_mut(&parent_id).expect("group")["shapes"] = json!(ids);
                    // ROOT_ID keeps the children on purpose.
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

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_group",
        &json!({
            "fileId": FILE_ID, "name": "Pair", "shapeIds": [RECT_ID, OTHER_ID]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(
        payload(&result)["verified"],
        json!(false),
        "the old parent still lists the children"
    );
}
/// Shapes inside a component copy cannot be grouped: Penpot's `valid-move?`
/// gate silently skips the `mov-objects` of the group's children, so the
/// tool refuses before the first write instead of leaving an empty group.
#[test]
fn create_group_refuses_shapes_inside_a_component_copy() {
    const COPY_ID: &str = "66666666-6666-4666-8666-666666666666";
    const MAIN_ID: &str = "77777777-7777-4777-8777-777777777777";
    const COMPONENT_ID: &str = "88888888-8888-4888-8888-888888888888";
    let objects = json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [COPY_ID]
        },
        COPY_ID: {
            "id": COPY_ID, "type": "frame", "name": "Card copy",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true, "shapeRef": MAIN_ID,
            "shapes": [RECT_ID, OTHER_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": COPY_ID, "frameId": COPY_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
            "shapeRef": MAIN_ID
        },
        OTHER_ID: {
            "id": OTHER_ID, "type": "rect", "name": "Second",
            "pageId": PAGE_ID, "parentId": COPY_ID, "frameId": COPY_ID,
            "x": 100, "y": 50, "width": 20, "height": 10, "rotation": 0,
            "shapeRef": MAIN_ID
        }
    });
    let http = Arc::new(RecordingHttp::ok(json!({
        "id": FILE_ID, "revn": 12, "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": objects } } }
    })));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_group",
        &json!({
            "fileId": FILE_ID, "name": "Pair", "shapeIds": [RECT_ID, OTHER_ID]
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("inside a component copy"), "{text}");
    assert_eq!(http.calls().len(), 1, "one read, no write");
}
