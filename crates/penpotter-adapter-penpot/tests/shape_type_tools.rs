//! Shape type creation scenarios (Design Model / Change Protocol context):
//! `penpot_create_frame`, `penpot_create_ellipse`, `penpot_create_path` and
//! `penpot_create_group`.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{BodyEncoding, PenpotRequest, PenpotResponse};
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
        for change in &support::changes_of(request) {
            match change["type"].as_str() {
                Some("add-obj") => {
                    let id = change["id"].as_str().expect("shape id").to_string();
                    let frame_id = change["frame-id"]
                        .as_str()
                        .unwrap_or(ROOT_ID)
                        .to_string();
                    // Penpot sets the stored parentId/frameId from the change
                    // fields (`parent-id` defaults to `frame-id`).
                    let parent = change["parent-id"]
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| frame_id.clone());
                    let mut object = change["obj"].clone();
                    object["id"] = json!(id);
                    object["parentId"] = json!(parent);
                    object["frameId"] = json!(frame_id);
                    let objects = state.1.as_object_mut().expect("objects");
                    objects.insert(id.clone(), object);
                    // Penpot registers a new object in its parent's shapes list.
                    let list = objects
                        .get_mut(&parent)
                        .unwrap_or_else(|| panic!("stored parent {parent}"))
                        .get_mut("shapes")
                        .and_then(Value::as_array_mut)
                        .unwrap_or_else(|| panic!("parent {parent} has no shapes list"));
                    if !list.iter().any(|child| child.as_str() == Some(id.as_str())) {
                        list.push(json!(id));
                    }
                }
                Some("mod-obj") => {
                    let id = change["id"].as_str().expect("shape id");
                    let shape = state
                        .1
                        .get_mut(id)
                        .unwrap_or_else(|| panic!("stored shape {id}"));
                    for op in change["operations"].as_array().expect("operations") {
                        let key = support::stored_attr(op["attr"].as_str().expect("attr"));
                        shape[key.as_str()] = op["val"].clone();
                    }
                }
                Some("mov-objects") => {
                    let parent_id = change["parent-id"].as_str().expect("parent id").to_string();
                    let ids: Vec<String> = change["shapes"]
                        .as_array()
                        .expect("shapes")
                        .iter()
                        .filter_map(|id| id.as_str().map(str::to_string))
                        .collect();
                    let index = change["index"].as_u64();
                    let objects = state.1.as_object_mut().expect("objects");
                    let parent = objects.get(&parent_id).cloned().expect("stored parent");
                    let frame_id = if parent["type"] == json!("frame") {
                        parent_id.clone()
                    } else {
                        parent["frameId"]
                            .as_str()
                            .unwrap_or(ROOT_ID)
                            .to_string()
                    };
                    for id in &ids {
                        let old = objects
                            .get(id)
                            .and_then(|shape| shape.get("parentId"))
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        if let Some(old) = old.filter(|old| old != &parent_id) {
                            if let Some(list) = objects
                                .get_mut(&old)
                                .and_then(|parent| parent.get_mut("shapes"))
                                .and_then(Value::as_array_mut)
                            {
                                list.retain(|child| child.as_str() != Some(id.as_str()));
                            }
                        }
                        let shape = objects.get_mut(id).expect("moved shape");
                        shape["parentId"] = json!(parent_id);
                        shape["frameId"] = json!(frame_id);
                    }
                    let list = objects
                        .get_mut(&parent_id)
                        .and_then(|parent| parent.get_mut("shapes"))
                        .and_then(Value::as_array_mut)
                        .expect("parent shapes");
                    list.retain(|child| !ids.iter().any(|id| child.as_str() == Some(id.as_str())));
                    match index {
                        Some(at) => {
                            for (offset, id) in ids.iter().enumerate() {
                                let position = (at as usize + offset).min(list.len());
                                list.insert(position, json!(id));
                            }
                        }
                        None => list.extend(ids.iter().map(|id| json!(id))),
                    }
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

#[test]
fn create_path_sends_add_obj_with_the_content_string_and_verifies_it() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_path",
        &json!({
            "fileId": FILE_ID, "name": "Triangle",
            "path": "M 10 10 L 50 10 L 50 40 Z",
            "x": 10.0, "y": 10.0, "width": 40.0, "height": 30.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["type"], json!("path"));
    assert_eq!(payload["content"], json!("M 10 10 L 50 10 L 50 40 Z"));

    let calls = http.calls();
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["obj"]["type"], json!("path"));
    assert_eq!(change["obj"]["content"], json!("M 10 10 L 50 10 L 50 40 Z"));
    assert_eq!(change["obj"]["width"], json!(40.0));
}

#[test]
fn create_path_requires_path_content_without_a_request() {
    let http = stateful().1;
    let dispatcher = support::dispatcher(Arc::clone(&http));
    let missing = dispatcher.call(
        "penpot_create_path",
        &json!({
            "fileId": FILE_ID, "name": "Triangle",
            "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&missing));
    assert!(support::text_of(&missing).contains("missing required argument path"));
    let blank = dispatcher.call(
        "penpot_create_path",
        &json!({
            "fileId": FILE_ID, "name": "Triangle", "path": "   ",
            "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&blank));
    assert!(http.calls().is_empty(), "no request for a refused call");
}

fn group_objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "x": 0, "y": 0, "width": 800, "height": 600, "shapes": [RECT_ID, OTHER_ROOT_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
            "selrect": { "x": 10, "y": 20, "width": 30, "height": 40,
                         "x1": 10, "y1": 20, "x2": 40, "y2": 60 }
        },
        OTHER_ROOT_ID: {
            "id": OTHER_ROOT_ID, "type": "rect", "name": "Second",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 100, "y": 50, "width": 20, "height": 10, "rotation": 0,
            "selrect": { "x": 100, "y": 50, "width": 20, "height": 10,
                         "x1": 100, "y1": 50, "x2": 120, "y2": 60 }
        }
    })
}

#[test]
fn create_group_adds_the_group_and_moves_the_children_into_it() {
    let (state, http) = stateful_with(group_objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_group",
        &json!({
            "fileId": FILE_ID, "name": "Pair",
            "shapeIds": [RECT_ID, OTHER_ROOT_ID]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["groupedShapes"], json!(2));
    let group_id = payload["shapeId"].as_str().expect("group id").to_string();

    let calls = http.calls();
    assert_eq!(calls.len(), 5, "read -> add-obj -> read -> mov-objects -> read");
    let add = support::changes_of(&calls[1]);
    assert_eq!(add.len(), 1);
    assert_eq!(add[0]["type"], json!("add-obj"));
    assert_eq!(add[0]["obj"]["type"], json!("group"));
    assert_eq!(add[0]["frame-id"], json!(ROOT_ID));
    assert_eq!(add[0]["parent-id"], json!(ROOT_ID));
    assert_eq!(add[0]["obj"]["x"], json!(10.0));
    assert_eq!(add[0]["obj"]["y"], json!(20.0));
    assert_eq!(add[0]["obj"]["width"], json!(110.0), "union of both boxes");
    assert_eq!(add[0]["obj"]["height"], json!(40.0), "union of both boxes");
    assert_eq!(calls[3].encoding, BodyEncoding::Transit);
    let changes = support::changes_of(&calls[3]);
    assert_eq!(changes.len(), 1, "one mov-objects change moves both children");
    assert_eq!(changes[0]["type"], json!("mov-objects"));
    assert_eq!(changes[0]["page-id"], json!(PAGE_ID));
    assert_eq!(changes[0]["parent-id"], json!(group_id));
    assert_eq!(changes[0]["shapes"], json!([RECT_ID, OTHER_ROOT_ID]));

    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[&group_id]["shapes"], json!([RECT_ID, OTHER_ROOT_ID]));
    assert_eq!(stored[RECT_ID]["parentId"], json!(group_id));
    assert_eq!(stored[RECT_ID]["frameId"], json!(ROOT_ID));
    assert_eq!(
        stored[ROOT_ID]["shapes"],
        json!([group_id]),
        "the old parent keeps only the group"
    );
}

#[test]
fn create_group_requires_at_least_two_shapes() {
    let http = stateful().1;
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_group",
        &json!({ "fileId": FILE_ID, "name": "Pair", "shapeIds": [RECT_ID] }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("at least two shapes"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty(), "no request for a refused call");
}
/// Grouping inside an existing group: the group object carries the frame as
/// its `frameId`, the parent group as its `parentId`, and the frame's list
/// stays what it was before the call.
#[test]
fn create_group_inside_another_group_keeps_frame_and_parent_apart() {
    const GROUP_ID: &str = "66666666-6666-4666-8666-666666666666";
    let objects = json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "x": 0, "y": 0, "width": 800, "height": 600, "shapes": [GROUP_ID]
        },
        GROUP_ID: {
            "id": GROUP_ID, "type": "group", "name": "Outer",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 300, "height": 200, "rotation": 0,
            "shapes": [RECT_ID, OTHER_ROOT_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": GROUP_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0
        },
        OTHER_ROOT_ID: {
            "id": OTHER_ROOT_ID, "type": "rect", "name": "Second",
            "pageId": PAGE_ID, "parentId": GROUP_ID, "frameId": ROOT_ID,
            "x": 100, "y": 50, "width": 20, "height": 10, "rotation": 0
        }
    });
    let (state, http) = stateful_with(objects);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_group",
        &json!({ "fileId": FILE_ID, "name": "Inner", "shapeIds": [RECT_ID, OTHER_ROOT_ID] }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    let inner = payload["shapeId"].as_str().expect("group id").to_string();
    let adds = support::changes_of(&http.calls()[1]);
    assert_eq!(adds[0]["obj"]["parentId"], json!(GROUP_ID));
    assert_eq!(adds[0]["obj"]["frameId"], json!(ROOT_ID));
    assert_eq!(adds[0]["frame-id"], json!(ROOT_ID));
    assert_eq!(adds[0]["parent-id"], json!(GROUP_ID));
    let moves = support::changes_of(&http.calls()[3]);
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0]["type"], json!("mov-objects"));
    assert_eq!(moves[0]["parent-id"], json!(inner));

    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[&inner]["parentId"], json!(GROUP_ID));
    assert_eq!(stored[&inner]["frameId"], json!(ROOT_ID));
    assert_eq!(stored[GROUP_ID]["shapes"], json!([inner]));
    assert_eq!(stored[ROOT_ID]["shapes"], json!([GROUP_ID]), "the frame is unchanged");
    assert_eq!(stored[RECT_ID]["parentId"], json!(inner));
}
