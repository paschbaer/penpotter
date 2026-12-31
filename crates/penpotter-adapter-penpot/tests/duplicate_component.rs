//! Component-boundary scenarios of `penpot_duplicate_shape`: cloning a shape
//! inside a component copy detaches the copy, cloning an instance root keeps
//! the component link, a nested instance head inside a plain frame keeps its
//! link, and the main instance of a component is refused.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const FRAME_ID: &str = "44444444-4444-4444-8444-444444444444";
const CHILD_ID: &str = "55555555-5555-4555-8555-555555555555";

fn stateful_with(objects: Value) -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
    support::structure_state(objects)
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

/// The fixture: `FRAME_ID` and `COPY_ID` are instance heads (`componentId` +
/// `componentRoot` + `shapeRef`), their children carry `shapeRef` and a
/// touched group; `copy_objects(true)` makes `FRAME_ID` the component main
/// (`mainInstance`), `copy_objects(false)` makes it a copy.
const COPY_ID: &str = "77777777-7777-4777-8777-777777777777";
const COPY_CHILD_ID: &str = "66666666-6666-4666-8666-666666666666";
const COMPONENT_ID: &str = "88888888-8888-4888-8888-888888888888";
const MAIN_REF_ID: &str = "99999999-9999-4999-8999-999999999999";

fn copy_objects(main: bool) -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "shapes": [FRAME_ID, COPY_ID]
        },
        FRAME_ID: {
            "id": FRAME_ID, "type": "frame", "name": "Card",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true,
            "mainInstance": main,
            "shapes": [CHILD_ID]
        },
        CHILD_ID: {
            "id": CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": FRAME_ID, "frameId": FRAME_ID,
            "x": 5, "y": 5, "width": 10, "height": 10, "rotation": 0,
            "shapeRef": MAIN_REF_ID, "touched": ["content-group"],
            "remoteSynced": true
        },
        COPY_ID: {
            "id": COPY_ID, "type": "frame", "name": "Card copy",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 200, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true, "shapeRef": FRAME_ID,
            "shapes": [COPY_CHILD_ID]
        },
        COPY_CHILD_ID: {
            "id": COPY_CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": COPY_ID, "frameId": COPY_ID,
            "x": 5, "y": 5, "width": 10, "height": 10, "rotation": 0,
            "shapeRef": MAIN_REF_ID, "touched": ["content-group"]
        }
    })
}

/// A shape inside a component copy is duplicated as a detached plain shape:
/// the copy must not keep `shapeRef`, or two children of the copy would refer
/// to the same main shape (Penpot's `duplicate-ref`).
#[test]
fn duplicate_shape_detaches_a_copy_inside_a_component_copy() {
    let (state, http) = stateful_with(copy_objects(false));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": CHILD_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let copy_id = payload(&result)["shapeId"]
        .as_str()
        .expect("copy id")
        .to_string();
    let add = &http.calls()[1].body["changes"][0];
    assert_eq!(add["obj"].get("shapeRef"), None, "detached: {}", add["obj"]);
    assert_eq!(add["obj"].get("touched"), None, "detached: {}", add["obj"]);
    assert_eq!(add["obj"].get("remoteSynced"), None, "detached: {}", add["obj"]);
    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[&copy_id].get("shapeRef"), None);
}

/// Duplicating an instance root keeps the component link: the copy is another
/// instance of the same component, as in Penpot's own duplicate.
#[test]
fn duplicate_shape_keeps_the_component_link_of_an_instance_root() {
    let (state, http) = stateful_with(copy_objects(false));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": COPY_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let copy_id = payload(&result)["shapeId"]
        .as_str()
        .expect("copy id")
        .to_string();
    let adds = support::changes_of(&http.calls()[1]);
    assert_eq!(adds.len(), 2, "the copy root and its child");
    assert_eq!(adds[0]["obj"]["componentId"], json!(COMPONENT_ID));
    assert_eq!(adds[0]["obj"]["shapeRef"], json!(FRAME_ID));
    assert_eq!(adds[0]["obj"]["componentRoot"], json!(true));
    assert_eq!(adds[1]["obj"]["shapeRef"], json!(MAIN_REF_ID));
    assert_eq!(
        adds[1]["obj"]["touched"],
        json!(["content-group"]),
        "a linked copy keeps its overrides"
    );
    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[&copy_id]["shapeRef"], json!(FRAME_ID));
}

/// The main instance of a component cannot be cloned verbatim (Penpot refuses
/// the copy with a bare `referential-integrity` error); the tool refuses it
/// before any request.
#[test]
fn duplicate_shape_refuses_the_main_instance_of_a_component() {
    let (_state, http) = stateful_with(copy_objects(true));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("main instance of a component"), "{text}");
    assert_eq!(http.calls().len(), 1, "one read, no write");
}

/// A nested instance head inside a plain frame keeps its component link on
/// the copy (Penpot carries `duplicating-component?` down the subtree), while
/// the plain shapes of that copy are detached.
#[test]
fn duplicate_shape_keeps_a_nested_instance_head_inside_a_plain_frame() {
    const INNER_ID: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    const INNER_CHILD_ID: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    let objects = json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "shapes": [FRAME_ID]
        },
        FRAME_ID: {
            "id": FRAME_ID, "type": "frame", "name": "Card",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "shapes": [CHILD_ID, INNER_ID]
        },
        CHILD_ID: {
            "id": CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": FRAME_ID, "frameId": FRAME_ID,
            "x": 5, "y": 5, "width": 10, "height": 10, "rotation": 0,
            "shapeRef": MAIN_REF_ID
        },
        INNER_ID: {
            "id": INNER_ID, "type": "frame", "name": "Badge copy",
            "pageId": PAGE_ID, "parentId": FRAME_ID, "frameId": FRAME_ID,
            "x": 20, "y": 5, "width": 30, "height": 20, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true, "shapeRef": MAIN_REF_ID,
            "shapes": [INNER_CHILD_ID]
        },
        INNER_CHILD_ID: {
            "id": INNER_CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": INNER_ID, "frameId": INNER_ID,
            "x": 22, "y": 7, "width": 5, "height": 5, "rotation": 0,
            "shapeRef": MAIN_REF_ID
        }
    });
    let (_state, http) = stateful_with(objects);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let adds = support::changes_of(&http.calls()[1]);
    assert_eq!(adds.len(), 4, "the frame, its child and the nested copy");
    let heads: Vec<&Value> = adds
        .iter()
        .filter(|add| add["obj"].get("componentId").is_some())
        .collect();
    assert_eq!(heads.len(), 1, "only the nested head keeps its component link");
    assert_eq!(heads[0]["obj"]["componentRoot"], json!(true));
    assert_eq!(heads[0]["obj"]["shapeRef"], json!(MAIN_REF_ID));
    let with_ref: Vec<&Value> = adds
        .iter()
        .filter(|add| add["obj"].get("shapeRef").is_some())
        .collect();
    assert_eq!(
        with_ref.len(),
        2,
        "the nested head and its child keep shapeRef, the plain sibling does not"
    );
}

/// A plain frame that contains the component main cannot be cloned either:
/// the copy would hold a second main of the same component.
#[test]
fn duplicate_shape_refuses_a_plain_frame_that_contains_a_component_main() {
    const WRAP_ID: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    let objects = json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "shapes": [WRAP_ID]
        },
        WRAP_ID: {
            "id": WRAP_ID, "type": "frame", "name": "Wrapper",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 200, "height": 100, "rotation": 0,
            "shapes": [FRAME_ID]
        },
        FRAME_ID: {
            "id": FRAME_ID, "type": "frame", "name": "Card",
            "pageId": PAGE_ID, "parentId": WRAP_ID, "frameId": WRAP_ID,
            "x": 10, "y": 10, "width": 100, "height": 80, "rotation": 0,
            "componentId": COMPONENT_ID, "componentFile": FILE_ID,
            "componentRoot": true, "mainInstance": true,
            "shapes": []
        }
    });
    let (_state, http) = stateful_with(objects);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_shape",
        &json!({ "fileId": FILE_ID, "shapeId": WRAP_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("contains the component main instance"), "{text}");
    assert_eq!(http.calls().len(), 1, "one read, no write");
}
