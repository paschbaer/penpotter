//! Page write tool scenarios (Change Protocol / Pages context): creating,
//! renaming, deleting and duplicating a page of a Penpot file.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const PAGE_B_ID: &str = "33333333-3333-4333-8333-333333333333";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const PARENT_ID: &str = "44444444-4444-4444-8444-444444444444";
const CHILD_ID: &str = "55555555-5555-4555-8555-555555555555";

/// A page with a root frame, a nested frame and a child rect inside it.
fn objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root",
            "shapes": [PARENT_ID]
        },
        PARENT_ID: {
            "id": PARENT_ID, "type": "frame", "name": "Card",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 80, "rotation": 0,
            "shapes": [CHILD_ID]
        },
        CHILD_ID: {
            "id": CHILD_ID, "type": "rect", "name": "Dot",
            "pageId": PAGE_ID, "parentId": PARENT_ID, "frameId": PARENT_ID,
            "x": 10, "y": 10, "width": 20, "height": 20, "rotation": 0
        }
    })
}

fn pages() -> Value {
    json!({
        PAGE_ID: { "name": "Page 1", "objects": objects() },
        PAGE_B_ID: { "name": "Page 2", "objects": {} }
    })
}

fn pages_without_page_b() -> Value {
    json!({ PAGE_ID: { "name": "Page 1", "objects": objects() } })
}

/// A stateful responder over the page index: `get-file` answers the stored
/// pages and revision, `update-file` applies the page changes and bumps the
/// revision.
fn stateful(pages: Value) -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
    let state = Arc::new(Mutex::new((12u64, pages)));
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
                    "data": { "pagesIndex": state.1 }
                }),
            });
        }
        let pages = state.1.as_object_mut().expect("pages");
        for change in request.body["changes"].as_array().expect("changes array") {
            match change["type"].as_str() {
                Some("add-page") => {
                    let id = change["id"].as_str().expect("page id").to_string();
                    let name = change["name"].clone();
                    pages.insert(id, json!({ "name": name, "objects": {} }));
                }
                Some("mod-page") => {
                    let id = change["id"].as_str().expect("page id");
                    pages.get_mut(id).expect("page")["name"] = change["name"].clone();
                }
                Some("del-page") => {
                    let id = change["id"].as_str().expect("page id");
                    pages.remove(id).expect("page");
                }
                Some("add-obj") => {
                    let page = change["page-id"].as_str().expect("page id");
                    let id = change["id"].as_str().expect("shape id").to_string();
                    let object = change["obj"].clone();
                    pages
                        .get_mut(page)
                        .expect("page")
                        .get_mut("objects")
                        .expect("objects")
                        .as_object_mut()
                        .expect("object map")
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
fn create_page_sends_one_add_page_change_and_verifies_it() {
    let (_state, http) = stateful(pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_page",
        &json!({ "fileId": FILE_ID, "name": "Page 3" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["name"], json!("Page 3"));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));
    let page_id = payload["pageId"].as_str().expect("new page id");
    assert_eq!(page_id.len(), 36, "fresh uuid: {page_id}");

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> add-page -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("add-page"));
    assert_eq!(change["id"], json!(page_id));
    assert_eq!(change["name"], json!("Page 3"));
}

#[test]
fn rename_page_sends_mod_page_and_reports_the_read_back() {
    let (_state, http) = stateful(pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_rename_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_B_ID, "name": "Handoff" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["observedName"], json!("Handoff"));
    let change = &http.calls()[1].body["changes"][0];
    assert_eq!(change["type"], json!("mod-page"));
    assert_eq!(change["id"], json!(PAGE_B_ID));
    assert_eq!(change["name"], json!("Handoff"));
}

#[test]
fn rename_page_refuses_a_page_the_file_does_not_contain() {
    let (_state, http) = stateful(pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_rename_page",
        &json!({ "fileId": FILE_ID, "pageId": "not-a-page", "name": "X" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("is not in file"),
        "{}",
        support::text_of(&result)
    );
    assert_eq!(http.calls().len(), 1, "one read, no write");
}

#[test]
fn delete_page_refuses_the_only_page_of_a_file() {
    let (_state, http) = stateful(pages_without_page_b());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_ID, "recursive": true }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("only page"),
        "{}",
        support::text_of(&result)
    );
    assert_eq!(http.calls().len(), 1, "one read, no write");
}

#[test]
fn delete_page_needs_recursive_for_a_page_that_holds_shapes() {
    let (_state, http) = stateful(pages());
    let refused = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&refused));
    assert!(
        support::text_of(&refused).contains("recursive: true"),
        "{}",
        support::text_of(&refused)
    );
    assert_eq!(http.calls().len(), 1, "one read, no write");

    let (_state, http) = stateful(pages());
    let deleted = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_ID, "recursive": true }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&deleted), "{}", support::text_of(&deleted));
    let payload = payload(&deleted);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(
        payload["deletedShapes"],
        json!(2),
        "the frame and its child (the root frame is not counted)"
    );
    let change = &http.calls()[1].body["changes"][0];
    assert_eq!(change["type"], json!("del-page"));
    assert_eq!(change["id"], json!(PAGE_ID));
}

#[test]
fn delete_page_deletes_an_empty_page_without_recursive() {
    let (_state, http) = stateful(pages());
    let deleted = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_B_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&deleted), "{}", support::text_of(&deleted));
    assert_eq!(payload(&deleted)["verified"], json!(true));
}

#[test]
fn duplicate_page_adds_the_page_and_cloned_objects_with_fresh_ids() {
    let (state, http) = stateful(pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["copiedShapes"], json!(2), "the frame and its child");
    assert_eq!(payload["name"], json!("Page 1 copy"));
    let new_page = payload["pageId"].as_str().expect("new page id").to_string();

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> update -> read");
    let changes = calls[1].body["changes"].as_array().expect("changes");
    assert_eq!(changes[0]["type"], json!("add-page"));
    assert_eq!(changes[0]["id"], json!(new_page));
    assert_eq!(changes[0]["name"], json!("Page 1 copy"));
    assert_eq!(changes.len(), 3, "add-page plus two add-obj changes");

    let parent = &changes[1];
    let child = &changes[2];
    assert_eq!(parent["type"], json!("add-obj"), "parents before children");
    assert_eq!(child["type"], json!("add-obj"));
    let new_parent = parent["id"].as_str().expect("new parent id");
    let new_child = child["id"].as_str().expect("new child id");
    assert_ne!(new_parent, PARENT_ID);
    assert_ne!(new_child, CHILD_ID);
    assert_eq!(parent["page-id"], json!(new_page));
    assert_eq!(child["frame-id"], json!(new_parent), "the child follows its copy");
    assert_eq!(child["obj"]["parentId"], json!(new_parent));
    assert_eq!(parent["obj"]["shapes"], json!([new_child]));
    assert_eq!(parent["obj"]["pageId"], json!(new_page));

    let stored = state.lock().expect("state").1.clone();
    let copied = stored[new_page]["objects"].as_object().expect("objects");
    assert!(copied.contains_key(new_parent));
    assert!(copied.contains_key(new_child));
    assert!(!copied.contains_key(PARENT_ID), "no id of the source page is reused");
}

#[test]
fn duplicate_page_accepts_an_explicit_name() {
    let (_state, http) = stateful(pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_B_ID, "name": "Kopie" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["name"], json!("Kopie"));
    assert_eq!(payload["copiedShapes"], json!(0));
}

#[test]
fn page_tools_reject_an_undeclared_argument_without_a_request() {
    let (_state, http) = stateful(pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_page",
        &json!({ "fileId": FILE_ID, "name": "Page 3", "notInTheSchema": 1 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("unknown argument"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty());
}

const PAGE_X: &str = "66666666-6666-4666-8666-666666666666";
const LEAF_X: &str = "77777777-7777-4777-8777-777777777777";

/// A page whose root frame carries the page id (the fallback shape of
/// `root_frame_id`) plus an empty second page.
fn page_with_page_id_root() -> Value {
    json!({
        PAGE_X: { "name": "Solo", "objects": {
            PAGE_X: {
                "id": PAGE_X, "type": "frame", "name": "Root",
                "shapes": [LEAF_X]
            },
            LEAF_X: {
                "id": LEAF_X, "type": "rect", "name": "Leaf",
                "pageId": PAGE_X, "parentId": PAGE_X, "frameId": PAGE_X,
                "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
            }
        } },
        PAGE_B_ID: { "name": "Page 2", "objects": {} }
    })
}

#[test]
fn duplicate_page_points_cloned_top_level_objects_at_the_new_root_frame() {
    let (_state, http) = stateful(page_with_page_id_root());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_X }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["copiedShapes"], json!(1));
    let new_page = payload["pageId"].as_str().expect("new page id");
    let change = &http.calls()[1].body["changes"][1];
    assert_eq!(change["type"], json!("add-obj"));
    assert_eq!(
        change["frame-id"],
        json!(ROOT_ID),
        "the source root frame id is not reused"
    );
    assert_eq!(change["obj"]["parentId"], json!(ROOT_ID));
    assert_eq!(change["obj"]["frameId"], json!(ROOT_ID));
    assert_eq!(change["obj"]["pageId"], json!(new_page));
    assert_ne!(new_page, PAGE_X);
}

/// A page whose two shapes name each other as parent, beside the root frame.
fn cyclic_pages() -> Value {
    json!({
        PAGE_X: { "name": "Cycle", "objects": {
            ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root", "shapes": [LEAF_X] },
            LEAF_X: {
                "id": LEAF_X, "type": "rect", "name": "A",
                "parentId": PARENT_ID, "frameId": ROOT_ID,
                "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
            },
            PARENT_ID: {
                "id": PARENT_ID, "type": "rect", "name": "B",
                "parentId": LEAF_X, "frameId": ROOT_ID,
                "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
            }
        } },
        PAGE_B_ID: { "name": "Page 2", "objects": {} }
    })
}

#[test]
fn duplicate_page_refuses_a_parent_cycle() {
    let (_state, http) = stateful(cyclic_pages());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_X }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("penpot_duplicate_page"), "{text}");
    assert!(text.contains("cycle"), "{text}");
    assert_eq!(http.calls().len(), 1, "one read, no write");
}

/// A page whose object map lists the child before its parent.
fn pages_child_first() -> Value {
    json!({
        PAGE_X: { "name": "Leaf first", "objects": {
            LEAF_X: {
                "id": LEAF_X, "type": "rect", "name": "Child",
                "pageId": PAGE_X, "parentId": PARENT_ID, "frameId": PARENT_ID,
                "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
            },
            PARENT_ID: {
                "id": PARENT_ID, "type": "frame", "name": "Parent",
                "pageId": PAGE_X, "parentId": ROOT_ID, "frameId": ROOT_ID,
                "x": 0, "y": 0, "width": 10, "height": 10, "rotation": 0,
                "shapes": [LEAF_X]
            },
            ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root", "shapes": [PARENT_ID] }
        } },
        PAGE_B_ID: { "name": "Page 2", "objects": {} }
    })
}

#[test]
fn duplicate_page_adds_a_parent_before_a_child_listed_earlier() {
    let (_state, http) = stateful(pages_child_first());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_duplicate_page",
        &json!({ "fileId": FILE_ID, "pageId": PAGE_X }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["copiedShapes"], json!(2));
    assert_eq!(payload["verified"], json!(true));

    let changes = http.calls()[1].body["changes"]
        .as_array()
        .expect("changes")
        .clone();
    assert_eq!(changes.len(), 3, "add-page plus two add-obj changes");
    assert_eq!(changes[1]["obj"]["name"], json!("Parent"), "parent first");
    assert_eq!(changes[2]["obj"]["name"], json!("Child"), "child after");
    let new_parent = changes[1]["id"].clone();
    assert_eq!(changes[2]["frame-id"], new_parent);
    assert_eq!(changes[2]["obj"]["parentId"], new_parent);
}
