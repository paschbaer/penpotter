//! Text write tool scenarios (Design Editing context): rewriting the content
//! tree of a text shape, creating a text shape and changing its typography.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const TEXT_ID: &str = "33333333-3333-4333-8333-333333333333";
const RECT_ID: &str = "44444444-4444-4444-8444-444444444444";

fn paragraph(text: &str, font_size: &str) -> Value {
    json!({
        "id": "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        "type": "paragraph",
        "fontFamily": "sourcesanspro",
        "fontSize": font_size,
        "fontWeight": "400",
        "children": [{ "type": "text", "text": text }]
    })
}

fn content(texts: &[&str], font_size: &str) -> Value {
    let children: Vec<Value> = texts.iter().map(|text| paragraph(text, font_size)).collect();
    json!({
        "id": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        "type": "root",
        "children": [{ "type": "paragraph-set", "children": children }]
    })
}

fn objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "x": 0, "y": 0, "width": 800, "height": 600,
            "shapes": [TEXT_ID, RECT_ID]
        },
        TEXT_ID: {
            "id": TEXT_ID, "type": "text", "name": "Heading",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0,
            "content": content(&["Old", "text"], "20")
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0
        }
    })
}

/// A stateful responder: `get-file` answers the stored objects and revision,
/// `update-file` applies the changes to the stored objects and bumps the
/// revision — so the read-back reflects the written change.
fn stateful(objects: Value) -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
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
                    state.1.as_object_mut().expect("objects").insert(id, object);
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
fn set_shape_text_rewrites_the_content_tree_and_verifies_by_read_back() {
    let (state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_text",
        &json!({ "fileId": FILE_ID, "shapeId": TEXT_ID, "text": "Hello\nworld" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["text"], json!("Hello\nworld"));
    assert_eq!(payload["paragraphs"], json!(2));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> mod-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("mod-obj"));
    assert_eq!(change["id"], json!(TEXT_ID));
    assert_eq!(change["page-id"], json!(PAGE_ID));
    assert_eq!(change["operations"][0]["attr"], json!("content"));

    let stored = state.lock().expect("state").1.clone();
    let tree = &stored[TEXT_ID]["content"];
    assert_eq!(tree["type"], json!("root"));
    let paragraphs = &tree["children"][0]["children"];
    assert_eq!(paragraphs.as_array().map(Vec::len), Some(2));
    assert_eq!(paragraphs[0]["fontSize"], json!("20"), "existing typography is kept");
    assert_eq!(paragraphs[0]["children"][0]["text"], json!("Hello"));
    assert_eq!(paragraphs[1]["children"][0]["text"], json!("world"));
}

#[test]
fn set_shape_text_refuses_a_shape_that_is_not_a_text_shape() {
    let (_state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_text",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "text": "x" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("not a text shape"), "{text}");
    let calls = http.calls();
    assert_eq!(calls.len(), 1, "one read, no write: a refused call changes nothing");
    assert!(calls[0].url.ends_with("/get-file"));
}

#[test]
fn set_shape_text_accepts_empty_text() {
    let (_state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_text",
        &json!({ "fileId": FILE_ID, "shapeId": TEXT_ID, "text": "" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["paragraphs"], json!(1));
    assert_eq!(payload["text"], json!(""));
}

#[test]
fn create_text_sends_add_obj_with_a_text_object_and_verifies_it() {
    let (_state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_text",
        &json!({
            "fileId": FILE_ID, "name": "Label", "text": "Hi",
            "x": 10.0, "y": 20.0, "width": 120.0, "height": 40.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["pageId"], json!(PAGE_ID));
    assert_eq!(payload["frameId"], json!(ROOT_ID));
    assert_eq!(payload["text"], json!("Hi"));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> add-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("add-obj"));
    assert_eq!(change["page-id"], json!(PAGE_ID));
    assert_eq!(change["frame-id"], json!(ROOT_ID));
    assert_eq!(change["obj"]["type"], json!("text"));
    assert_eq!(change["obj"]["name"], json!("Label"));
    assert_eq!(change["obj"]["content"]["type"], json!("root"));
    assert_eq!(change["obj"]["width"], json!(120.0));
}

#[test]
fn create_text_rejects_a_non_positive_size_without_a_request() {
    let (_state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_text",
        &json!({
            "fileId": FILE_ID, "name": "Label", "text": "Hi",
            "x": 0.0, "y": 0.0, "width": 0.0, "height": 40.0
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
fn set_shape_typography_updates_every_paragraph_and_verifies() {
    let (state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_typography",
        &json!({ "fileId": FILE_ID, "shapeId": TEXT_ID, "fontSize": "18", "fontWeight": "700" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["typography"]["fontSize"], json!("18"));
    assert_eq!(payload["typography"]["fontWeight"], json!("700"));

    let stored = state.lock().expect("state").1.clone();
    for paragraph in stored[TEXT_ID]["content"]["children"][0]["children"]
        .as_array()
        .expect("paragraphs")
    {
        assert_eq!(paragraph["fontSize"], json!("18"));
        assert_eq!(paragraph["fontWeight"], json!("700"));
        assert_eq!(paragraph["fontFamily"], json!("sourcesanspro"), "untouched key");
    }
}

#[test]
fn set_shape_typography_requires_at_least_one_typography_argument() {
    let (_state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_typography",
        &json!({ "fileId": FILE_ID, "shapeId": TEXT_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("contract.invalid_arguments"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty());
}

#[test]
fn text_tools_reject_an_undeclared_argument_without_a_request() {
    let (_state, http) = stateful(objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_text",
        &json!({ "fileId": FILE_ID, "shapeId": TEXT_ID, "text": "x", "notInTheSchema": 1 }),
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

#[test]
fn set_shape_text_carries_the_typography_of_every_paragraph() {
    let mut objects = objects();
    objects[TEXT_ID]["content"]["children"][0]["children"][1]["fontSize"] = json!("40");
    let (state, http) = stateful(objects);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_text",
        &json!({ "fileId": FILE_ID, "shapeId": TEXT_ID, "text": "One\nTwo\nThree" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
    let stored = state.lock().expect("state").1.clone();
    let paragraphs = stored[TEXT_ID]["content"]["children"][0]["children"]
        .as_array()
        .expect("paragraphs")
        .clone();
    assert_eq!(paragraphs.len(), 3);
    assert_eq!(paragraphs[0]["fontSize"], json!("20"), "first paragraph style");
    assert_eq!(paragraphs[1]["fontSize"], json!("40"), "second paragraph style");
    assert_eq!(paragraphs[2]["fontSize"], json!("40"), "a new line carries the last style");
}
