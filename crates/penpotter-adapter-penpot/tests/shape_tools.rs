//! Semantic shape tool scenarios: catalog drift, compact projections and the
//! read → change → read-back flows of the six `penpot_*` shape tools over a
//! fake transport.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::shapes;
use penpotter_core::ToolDispatcher;
use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use serde_json::{json, Map, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "33333333-3333-4333-8333-333333333333";
const TEXT_ID: &str = "44444444-4444-4444-8444-444444444444";
const OTHER_PAGE_ID: &str = "55555555-5555-4555-8555-555555555555";
const OTHER_ROOT_ID: &str = "66666666-6666-4666-8666-666666666666";

/// The objects of the fake page: root frame plus one rect and one text.
fn page_objects() -> Value {
    json!({
        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "x": 0, "y": 0, "width": 800, "height": 600,
            "shapes": [RECT_ID, TEXT_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
            "fills": [{ "fill-color": "#000000" }],
            "selrect": { "x": 10, "y": 20, "width": 30, "height": 40,
                         "x1": 10, "y1": 20, "x2": 40, "y2": 60 }
        },
        TEXT_ID: {
            "id": TEXT_ID, "type": "text", "name": "Heading",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
        }
    })
}

fn file(revn: u64, objects: Value) -> Value {
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": objects } } }
    })
}

fn plain_file(revn: u64) -> Value {
    file(revn, page_objects())
}

/// The same file plus a second page with its own root frame.
fn two_page_file() -> Value {
    json!({
        "id": FILE_ID,
        "revn": 12,
        "vern": 3,
        "data": { "pagesIndex": {
            PAGE_ID: { "name": "Page 1", "objects": page_objects() },
            OTHER_PAGE_ID: { "name": "Page 2", "objects": {
                OTHER_ROOT_ID: { "id": OTHER_ROOT_ID, "type": "frame", "name": "Other Frame" }
            } }
        } }
    })
}

/// The same file with the rect carrying `name`.
fn file_with_rect_name(revn: u64, name: &str) -> Value {
    let mut objects = page_objects();
    objects
        .as_object_mut()
        .expect("objects map")
        .get_mut(RECT_ID)
        .expect("rect object")["name"] = json!(name);
    file(revn, objects)
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

fn catalog() -> Vec<Value> {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-fixtures/tool-catalog.json"
    ))
    .expect("catalog fixture readable");
    let parsed: Value = serde_json::from_str(&raw).expect("catalog fixture is json");
    parsed.as_array().expect("catalog is an array").clone()
}

/// A schema-conformant value per declared property.
fn args_from_schema(entry: &Value) -> Value {
    let mut args = Map::new();
    if let Some(properties) = entry["inputSchema"]["properties"].as_object() {
        for (name, schema) in properties {
            let sample = match schema["type"].as_str() {
                Some("number") => json!(1.0),
                Some("integer") => json!(1),
                Some("boolean") => json!(true),
                Some("array") => match schema["items"]["enum"]
                    .as_array()
                    .and_then(|values| values.first())
                {
                    Some(first) => json!([first]),
                    // Without an enum a string item is sampled as a value, so
                    // the mapper is really exercised; other item types stay empty.
                    None if schema["items"]["type"] == json!("string") => json!(["value-1"]),
                    None => json!([]),
                },
                _ => json!("value-1"),
            };
            args.insert(name.clone(), sample);
        }
    }
    Value::Object(args)
}

#[test]
fn the_catalog_lists_every_shape_tool_and_its_schema_is_accepted() {
    let entries: Vec<Value> = catalog()
        .into_iter()
        .filter(|entry| {
            entry["name"]
                .as_str()
                .map(|name| shapes::TOOL_NAMES.contains(&name))
                .unwrap_or(false)
        })
        .collect();
    let mut listed: Vec<String> = entries
        .iter()
        .map(|entry| entry["name"].as_str().expect("tool name").to_string())
        .collect();
    listed.sort();
    let mut expected: Vec<String> = shapes::TOOL_NAMES
        .iter()
        .map(|name| name.to_string())
        .collect();
    expected.sort();
    assert_eq!(listed, expected, "catalog and adapter tool lists agree");

    for entry in entries {
        let name = entry["name"].as_str().expect("tool name").to_string();
        let args = args_from_schema(&entry);
        let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
            if request.url.ends_with("/get-file") {
                return Ok(PenpotResponse {
                    status: 200,
                    body: plain_file(12),
                });
            }
            Ok(PenpotResponse {
                status: 200,
                body: json!({ "revn": 13 }),
            })
        }));
        let result = support::dispatcher(Arc::clone(&http)).call(&name, &args, &json!({}), None);
        let text = support::text_of(&result);
        assert!(!text.contains("unknown argument"), "{name}: {text}");
        assert!(!text.contains("missing required argument"), "{name}: {text}");
        assert!(!http.calls().is_empty(), "{name} made no request");

        let mut extra = args.clone();
        extra["notInTheSchema"] = json!("x");
        let http = Arc::new(RecordingHttp::ok(json!({})));
        let rejected = support::dispatcher(Arc::clone(&http)).call(&name, &extra, &json!({}), None);
        assert!(support::is_error(&rejected), "{name} took an undeclared argument");
        assert!(
            support::text_of(&rejected).contains("contract.invalid_arguments"),
            "{name}: {}",
            support::text_of(&rejected)
        );
        assert!(http.calls().is_empty(), "{name} called the transport");
    }
}

#[test]
fn list_shapes_projects_the_matches_and_the_totals() {
    let http = Arc::new(RecordingHttp::ok(plain_file(12)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_list_shapes",
        &json!({ "fileId": FILE_ID, "type": "rect" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["fileId"], json!(FILE_ID));
    assert_eq!(payload["revn"], json!(12));
    assert_eq!(payload["totalShapes"], json!(3));
    assert_eq!(payload["matched"], json!(1));
    assert_eq!(payload["returned"], json!(1));
    assert_eq!(payload["truncated"], json!(false));
    assert_eq!(payload["shapes"][0]["id"], json!(RECT_ID));
    assert_eq!(payload["shapes"][0]["type"], json!("rect"));
    assert_eq!(payload["shapes"][0]["name"], json!("Rectangle"));
    assert_eq!(payload["pages"][0]["id"], json!(PAGE_ID));
    assert_eq!(payload["pages"][0]["shapes"], json!(4));
}

#[test]
fn list_shapes_applies_the_name_filter_and_the_limit() {
    let http = Arc::new(RecordingHttp::ok(plain_file(12)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_list_shapes",
        &json!({ "fileId": FILE_ID, "nameContains": "r", "limit": 1 }),
        &json!({}),
        None,
    );
    let payload = payload(&result);
    assert_eq!(payload["matched"], json!(2), "{payload}");
    assert_eq!(payload["returned"], json!(1));
    assert_eq!(payload["truncated"], json!(true));
    assert_eq!(payload["shapes"][0]["name"], json!("Root Frame"));
    assert_eq!(payload["shapes"].as_array().map(Vec::len), Some(1));

    let zero = support::dispatcher(Arc::clone(&http)).call(
        "penpot_list_shapes",
        &json!({ "fileId": FILE_ID, "limit": 0 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&zero));
    assert!(support::text_of(&zero).contains("limit must be at least 1"));
}

#[test]
fn get_shape_answers_a_compact_projection() {
    let http = Arc::new(RecordingHttp::ok(plain_file(12)));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_get_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["fileId"], json!(FILE_ID));
    assert_eq!(payload["shape"]["id"], json!(RECT_ID));
    assert_eq!(payload["shape"]["pageId"], json!(PAGE_ID));
    assert_eq!(payload["shape"]["parentId"], json!(ROOT_ID));
    assert_eq!(payload["shape"]["x"], json!(10));
    assert_eq!(payload["shape"]["selrect"]["x2"], json!(40));
    let text = support::text_of(&result);
    assert!(!text.contains("fills"), "the projection stays compact: {text}");

    let missing = support::dispatcher(Arc::clone(&http)).call(
        "penpot_get_shape",
        &json!({ "fileId": FILE_ID, "shapeId": "not-in-this-file" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&missing));
    assert!(
        support::text_of(&missing).contains("is not in file"),
        "{}",
        support::text_of(&missing)
    );
}

#[test]
fn rename_shape_sends_one_mod_obj_and_reports_the_read_back() {
    let state = Arc::new(Mutex::new((12u64, "Rectangle".to_string())));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file_with_rect_name(state.0, &state.1),
            });
        }
        let set = &request.body["changes"][0]["operations"][0];
        assert_eq!(set["attr"], json!("name"));
        state.0 += 1;
        state.1 = set["val"].as_str().expect("name value").to_string();
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_rename_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "name": "Renamed" }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["observedName"], json!("Renamed"));
    assert_eq!(payload["pageId"], json!(PAGE_ID));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read → mod-obj → read");
    let update = &calls[1].body;
    assert_eq!(update["id"], json!(FILE_ID));
    assert_eq!(update["revn"], json!(12));
    assert_eq!(update["vern"], json!(3));
    assert!(update["session-id"].is_string(), "{update}");
    assert_eq!(update["changes"][0]["type"], json!("mod-obj"));
    assert_eq!(update["changes"][0]["id"], json!(RECT_ID));
    assert_eq!(update["changes"][0]["page-id"], json!(PAGE_ID));
    assert_eq!(update["changes"][0]["operations"][0]["type"], json!("set"));
}

#[test]
fn a_rename_the_read_back_does_not_show_is_reported_unverified() {
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: plain_file(12),
            });
        }
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": 13 }),
        })
    }));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_rename_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "name": "Renamed" }),
        &json!({}),
        None,
    );
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(false));
    assert_eq!(payload["observedName"], json!("Rectangle"));
}

#[test]
fn create_rect_adds_a_rectangle_and_reports_the_read_back() {
    let state = Arc::new(Mutex::new((12u64, Option::<Value>::None)));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            let mut objects = page_objects();
            if let Some(shape) = &state.1 {
                let id = shape["id"].as_str().expect("shape id").to_string();
                objects
                    .as_object_mut()
                    .expect("objects map")
                    .insert(id, shape.clone());
            }
            return Ok(PenpotResponse {
                status: 200,
                body: file(state.0, objects),
            });
        }
        state.0 += 1;
        state.1 = Some(request.body["changes"][0]["obj"].clone());
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_rect",
        &json!({
            "fileId": FILE_ID, "name": "New rect",
            "x": 5.0, "y": 6.0, "width": 20.0, "height": 10.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["pageId"], json!(PAGE_ID));
    assert_eq!(payload["frameId"], json!(ROOT_ID));
    assert_eq!(payload["width"], json!(20.0));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read → add-obj → read");
    let add = &calls[1].body;
    assert_eq!(add["changes"][0]["type"], json!("add-obj"));
    assert_eq!(add["changes"][0]["page-id"], json!(PAGE_ID));
    assert_eq!(add["changes"][0]["frame-id"], json!(ROOT_ID));
    assert_eq!(add["changes"][0]["obj"]["name"], json!("New rect"));
    assert_eq!(add["changes"][0]["obj"]["width"], json!(20.0));
}

#[test]
fn create_rect_rejects_an_unknown_page_a_non_frame_parent_and_a_zero_size() {
    let http = Arc::new(RecordingHttp::ok(plain_file(12)));
    let page = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_rect",
        &json!({
            "fileId": FILE_ID, "pageId": "no-such-page", "name": "New rect",
            "x": 0.0, "y": 0.0, "width": 1.0, "height": 1.0
        }),
        &json!({}),
        None,
    );
    assert!(support::text_of(&page).contains("is not in file"), "{}", support::text_of(&page));

    let frame = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_rect",
        &json!({
            "fileId": FILE_ID, "frameId": RECT_ID, "name": "New rect",
            "x": 0.0, "y": 0.0, "width": 1.0, "height": 1.0
        }),
        &json!({}),
        None,
    );
    assert!(support::text_of(&frame).contains("is not a frame"), "{}", support::text_of(&frame));

    let zero = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_rect",
        &json!({
            "fileId": FILE_ID, "name": "New rect",
            "x": 0.0, "y": 0.0, "width": 0.0, "height": 1.0
        }),
        &json!({}),
        None,
    );
    assert!(support::text_of(&zero).contains("greater than zero"), "{}", support::text_of(&zero));

    let calls = http.calls();
    assert_eq!(calls.len(), 2, "the page and frame calls read the file once each");
    assert!(
        calls.iter().all(|call| call.url.ends_with("/get-file")),
        "no rejected call reached update-file"
    );
}

#[test]
fn create_rect_rejects_a_frame_from_another_page() {
    let http = Arc::new(RecordingHttp::ok(two_page_file()));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_rect",
        &json!({
            "fileId": FILE_ID, "pageId": PAGE_ID, "frameId": OTHER_ROOT_ID,
            "name": "New rect", "x": 5.0, "y": 6.0, "width": 20.0, "height": 10.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    let text = support::text_of(&result);
    assert!(text.contains("is not on page"), "{text}");
    let calls = http.calls();
    assert_eq!(calls.len(), 1, "only the file read may reach the transport");
    assert!(calls.iter().all(|call| call.url.ends_with("/get-file")));
}

#[test]
fn an_unreadable_file_answer_is_a_protocol_error() {
    // `data` is missing, so the pages cannot be parsed: every lookup must
    // report the parse failure instead of "shape not in file".
    let http = Arc::new(RecordingHttp::ok(
        json!({ "id": FILE_ID, "revn": 12, "vern": 3 }),
    ));
    let calls: [(&str, Value); 5] = [
        (
            "penpot_get_shape",
            json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        ),
        (
            "penpot_rename_shape",
            json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "name": "Renamed" }),
        ),
        (
            "penpot_set_shape_geometry",
            json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "x": 99.0 }),
        ),
        (
            "penpot_create_rect",
            json!({
                "fileId": FILE_ID, "name": "New rect",
                "x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0
            }),
        ),
        (
            "penpot_delete_shape",
            json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        ),
    ];
    for (tool, args) in calls {
        let result = support::dispatcher(Arc::clone(&http)).call(tool, &args, &json!({}), None);
        assert!(support::is_error(&result), "{tool}: {}", support::text_of(&result));
        let text = support::text_of(&result);
        assert!(text.contains("upstream.protocol"), "{tool}: {text}");
    }
}

#[test]
fn the_geometry_schema_demands_at_least_one_geometry_key() {
    let entry = catalog()
        .into_iter()
        .find(|entry| entry["name"] == json!("penpot_set_shape_geometry"))
        .expect("penpot_set_shape_geometry in the catalog");
    let schema = &entry["inputSchema"];
    let clauses = schema["anyOf"].as_array().expect("anyOf clauses");
    for key in ["x", "y", "width", "height"] {
        assert!(
            clauses.iter().any(|clause| clause["required"] == json!([key])),
            "anyOf is missing the {key} clause: {clauses:?}"
        );
    }
    let description = entry["description"].as_str().unwrap_or_default();
    assert!(
        description.contains("at least one"),
        "description must name the constraint: {description}"
    );
}

#[test]
fn create_rect_accepts_a_frame_of_the_requested_page() {
    let state = Arc::new(Mutex::new((12u64, Option::<Value>::None)));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            let mut answer = two_page_file();
            if let Some(shape) = &state.1 {
                let id = shape["id"].as_str().expect("shape id").to_string();
                answer["data"]["pagesIndex"][PAGE_ID]["objects"]
                    .as_object_mut()
                    .expect("objects map")
                    .insert(id, shape.clone());
            }
            answer["revn"] = json!(state.0);
            return Ok(PenpotResponse {
                status: 200,
                body: answer,
            });
        }
        state.0 += 1;
        state.1 = Some(request.body["changes"][0]["obj"].clone());
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_create_rect",
        &json!({
            "fileId": FILE_ID, "pageId": PAGE_ID, "frameId": ROOT_ID,
            "name": "In root frame", "x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["pageId"], json!(PAGE_ID));
    assert_eq!(payload["frameId"], json!(ROOT_ID));
    assert_eq!(http.calls().len(), 3, "read -> add-obj -> read");
}


const FRAME_ID: &str = "77777777-7777-4777-8777-777777777777";
const CHILD_A: &str = "88888888-8888-4888-8888-888888888888";
const CHILD_B: &str = "99999999-9999-4999-8999-999999999999";

/// The page plus a frame with two child rects: a container subtree.
fn container_objects() -> Value {
    let mut objects = page_objects();
    let map = objects.as_object_mut().expect("objects map");
    map.get_mut(ROOT_ID).expect("root frame")["shapes"] = json!([FRAME_ID, RECT_ID, TEXT_ID]);
    map.insert(
        FRAME_ID.to_string(),
        json!({
            "id": FRAME_ID, "type": "frame", "name": "Grouped",
            "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 100, "rotation": 0,
            "shapes": [CHILD_A, CHILD_B]
        }),
    );
    for (id, name) in [(CHILD_A, "Child A"), (CHILD_B, "Child B")] {
        map.insert(
            id.to_string(),
            json!({
                "id": id, "type": "rect", "name": name,
                "parentId": FRAME_ID, "frameId": FRAME_ID,
                "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
            }),
        );
    }
    objects
}

/// A fake file whose objects change on `update-file`: a `del-obj` change
/// removes the shape and its subtree, like Penpot's `delete-shape`.
fn deleting_transport(objects: Value) -> Arc<RecordingHttp> {
    let state = Arc::new(Mutex::new((12u64, objects)));
    let responder_state = Arc::clone(&state);
    Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            let body = file(state.0, state.1.clone());
            return Ok(PenpotResponse { status: 200, body });
        }
        for change in request.body["changes"].as_array().cloned().unwrap_or_default() {
            if change["type"] != json!("del-obj") {
                continue;
            }
            let id = change["id"].as_str().unwrap_or_default().to_string();
            let map = state.1.as_object_mut().expect("objects map");
            let mut doomed = vec![id];
            let mut index = 0;
            while index < doomed.len() {
                let current = doomed[index].clone();
                index += 1;
                if let Some(kids) = map.get(&current).and_then(|shape| shape["shapes"].as_array()) {
                    doomed.extend(kids.iter().filter_map(|kid| kid.as_str().map(str::to_string)));
                }
            }
            for id in &doomed {
                map.remove(id);
            }
            for shape in map.values_mut() {
                if let Some(list) = shape["shapes"].as_array_mut() {
                    list.retain(|kid| {
                        kid.as_str().map(|k| !doomed.iter().any(|d| d == k)).unwrap_or(true)
                    });
                }
            }
        }
        state.0 += 1;
        Ok(PenpotResponse { status: 200, body: json!({ "revn": state.0 }) })
    }))
}

#[test]
fn delete_shape_removes_a_leaf_and_verifies_it() {
    let http = deleting_transport(page_objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["deletedShapes"], json!(1));
    assert_eq!(payload["previousName"], json!("Rectangle"));
    assert_eq!(payload["kind"], json!("rect"));
    assert_eq!(payload["pageId"], json!(PAGE_ID));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> del-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["type"], json!("del-obj"));
    assert_eq!(change["id"], json!(RECT_ID));
    assert_eq!(change["page-id"], json!(PAGE_ID));
}

#[test]
fn delete_shape_refuses_a_container_unless_recursive_is_set() {
    let http = deleting_transport(container_objects());
    let refused = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&refused), "{}", support::text_of(&refused));
    let text = support::text_of(&refused);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("2 descendants"), "{text}");
    assert!(text.contains("recursive"), "the message must name recursive: {text}");
    let calls = http.calls();
    assert_eq!(calls.len(), 1, "only the file read may reach the transport");
    assert!(calls.iter().all(|call| call.url.ends_with("/get-file")));
}

#[test]
fn delete_shape_recursive_sends_one_change_and_verifies_the_subtree() {
    let http = deleting_transport(container_objects());
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID, "recursive": true }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["deletedShapes"], json!(3), "frame and two children");
    assert_eq!(payload["kind"], json!("frame"));
    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> one del-obj -> read");
    assert_eq!(
        calls[1].body["changes"].as_array().map(Vec::len),
        Some(1),
        "a container delete is one change, not one per child"
    );
}

#[test]
fn delete_shape_refuses_the_root_frame_and_the_page_id() {
    let http = deleting_transport(page_objects());
    for shape_id in [ROOT_ID, PAGE_ID] {
        let result = support::dispatcher(Arc::clone(&http)).call(
            "penpot_delete_shape",
            &json!({ "fileId": FILE_ID, "shapeId": shape_id, "recursive": true }),
            &json!({}),
            None,
        );
        assert!(support::is_error(&result), "{shape_id}");
        let text = support::text_of(&result);
        assert!(text.contains("contract.invalid_arguments"), "{shape_id}: {text}");
        assert!(text.contains("root frame"), "{shape_id}: {text}");
    }
    let calls = http.calls();
    assert_eq!(calls.len(), 2, "only the file reads reach the transport");
    assert!(calls.iter().all(|call| call.url.ends_with("/get-file")));
}

#[test]
fn delete_shape_rejects_an_unknown_shape_and_a_wrong_page() {
    let http = Arc::new(RecordingHttp::ok(two_page_file()));
    let missing = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": "not-in-this-file" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&missing));
    assert!(support::text_of(&missing).contains("contract.invalid_arguments"));
    assert!(support::text_of(&missing).contains("is not in file"));

    let wrong_page = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "pageId": OTHER_PAGE_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&wrong_page));
    assert!(support::text_of(&wrong_page).contains("contract.invalid_arguments"));
    assert!(
        support::text_of(&wrong_page).contains("is not on page"),
        "{}",
        support::text_of(&wrong_page)
    );
    let calls = http.calls();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.url.ends_with("/get-file")));
}

#[test]
fn the_delete_shape_schema_declares_the_recursive_flag() {
    let entry = catalog()
        .into_iter()
        .find(|entry| entry["name"] == json!("penpot_delete_shape"))
        .expect("penpot_delete_shape in the catalog");
    let schema = &entry["inputSchema"];
    assert_eq!(schema["required"], json!(["fileId", "shapeId"]));
    assert_eq!(schema["properties"]["recursive"]["type"], json!("boolean"));
    assert_eq!(schema["additionalProperties"], json!(false));
    let description = entry["description"].as_str().unwrap_or_default();
    assert!(
        description.contains("recursive"),
        "description must name recursive: {description}"
    );
}


/// The page plus a childless frame (an empty `shapes` list).
fn empty_frame_objects() -> Value {
    let mut objects = page_objects();
    let map = objects.as_object_mut().expect("objects map");
    map.get_mut(ROOT_ID).expect("root frame")["shapes"] = json!([FRAME_ID]);
    map.insert(
        FRAME_ID.to_string(),
        json!({
            "id": FRAME_ID, "type": "frame", "name": "Empty",
            "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 10, "height": 10, "rotation": 0,
            "shapes": []
        }),
    );
    objects
}

/// The page plus a nested subtree: frame -> group -> two rects.
fn nested_objects() -> Value {
    let mut objects = page_objects();
    let map = objects.as_object_mut().expect("objects map");
    map.get_mut(ROOT_ID).expect("root frame")["shapes"] = json!([FRAME_ID]);
    map.insert(
        FRAME_ID.to_string(),
        json!({
            "id": FRAME_ID, "type": "frame", "name": "Outer",
            "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 100, "height": 100, "rotation": 0,
            "shapes": [CHILD_A]
        }),
    );
    map.insert(
        CHILD_A.to_string(),
        json!({
            "id": CHILD_A, "type": "group", "name": "Inner",
            "parentId": FRAME_ID, "frameId": FRAME_ID,
            "x": 0, "y": 0, "width": 50, "height": 50, "rotation": 0,
            "shapes": [CHILD_B, RECT_ID]
        }),
    );
    for (id, name) in [(CHILD_B, "Leaf B"), (RECT_ID, "Leaf C")] {
        map.insert(
            id.to_string(),
            json!({
                "id": id, "type": "rect", "name": name,
                "parentId": CHILD_A, "frameId": FRAME_ID,
                "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
            }),
        );
    }
    objects
}

/// A frame without a `shapes` list whose child names it as `parentId` only.
fn parent_only_objects() -> Value {
    let mut objects = page_objects();
    let map = objects.as_object_mut().expect("objects map");
    map.get_mut(ROOT_ID).expect("root frame")["shapes"] = json!([FRAME_ID]);
    map.insert(
        FRAME_ID.to_string(),
        json!({
            "id": FRAME_ID, "type": "frame", "name": "No list",
            "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 0, "y": 0, "width": 10, "height": 10, "rotation": 0
        }),
    );
    map.insert(
        CHILD_A.to_string(),
        json!({
            "id": CHILD_A, "type": "rect", "name": "Points only",
            "parentId": FRAME_ID, "frameId": FRAME_ID,
            "x": 1, "y": 2, "width": 3, "height": 4, "rotation": 0
        }),
    );
    objects
}

#[test]
fn delete_shape_requires_recursive_for_an_empty_container() {
    let http = deleting_transport(empty_frame_objects());
    let refused = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&refused), "{}", support::text_of(&refused));
    let text = support::text_of(&refused);
    assert!(text.contains("is a frame with 0 descendants"), "{text}");
    assert!(text.contains("recursive"), "{text}");

    let deleted = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID, "recursive": true }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&deleted), "{}", support::text_of(&deleted));
    let payload = payload(&deleted);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["deletedShapes"], json!(1));
}

#[test]
fn delete_shape_refuses_a_container_whose_child_only_points_at_it() {
    let http = deleting_transport(parent_only_objects());
    let refused = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&refused), "{}", support::text_of(&refused));
    assert!(support::text_of(&refused).contains("is a frame with 0 descendants"));

    // Penpot's delete-shape walks the `shapes` lists, so the frame goes alone.
    let deleted = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID, "recursive": true }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&deleted), "{}", support::text_of(&deleted));
    let payload = payload(&deleted);
    assert_eq!(payload["deletedShapes"], json!(1));
    assert_eq!(payload["verified"], json!(true));
    let child = support::dispatcher(Arc::clone(&http)).call(
        "penpot_get_shape",
        &json!({ "fileId": FILE_ID, "shapeId": CHILD_A }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&child), "the child stays: {}", support::text_of(&child));
}

#[test]
fn delete_shape_recursive_counts_a_nested_subtree() {
    let http = deleting_transport(nested_objects());
    let refused = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&refused), "{}", support::text_of(&refused));
    assert!(
        support::text_of(&refused).contains("3 descendants"),
        "{}",
        support::text_of(&refused)
    );

    let deleted = support::dispatcher(Arc::clone(&http)).call(
        "penpot_delete_shape",
        &json!({ "fileId": FILE_ID, "shapeId": FRAME_ID, "recursive": true }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&deleted), "{}", support::text_of(&deleted));
    let payload = payload(&deleted);
    assert_eq!(payload["deletedShapes"], json!(4), "frame, group and two rects");
    assert_eq!(payload["verified"], json!(true));
}

/// The page plus the text shape's content tree, fills, strokes and component
/// flags: the detail scenario of `penpot_get_shape`.
fn detailed_objects() -> Value {
    let mut objects = page_objects();
    let map = objects.as_object_mut().expect("objects map");
    let text = map.get_mut(TEXT_ID).expect("text object");
    text["content"] = json!({
        "type": "root",
        "children": [{
            "type": "paragraph-set",
            "children": [
                {
                    "type": "paragraph", "fontFamily": "sourcesanspro", "fontId": "sourcesanspro",
                    "fontSize": "20", "fontWeight": "600", "fontStyle": "normal",
                    "lineHeight": "1.2", "letterSpacing": "0", "textAlign": "left",
                    "textTransform": "none", "textDecoration": "none",
                    "children": [
                        { "type": "text", "text": "Hello " },
                        { "type": "text", "text": "world" }
                    ]
                },
                {
                    "type": "paragraph", "fontFamily": "sourcesanspro", "fontSize": "14",
                    "children": [{ "type": "text", "text": "Second line" }]
                }
            ]
        }]
    });
    text["fills"] = json!([{ "fill-color": "#f2f4f7", "fill-opacity": 1 }]);
    text["strokes"] = json!([]);
    text["componentRoot"] = json!(true);
    text["mainInstance"] = json!(true);
    text["componentId"] = json!("cccccccc-cccc-4ccc-8ccc-cccccccccccc");
    text["componentFile"] = json!("dddddddd-dddd-4ddd-8ddd-dddddddddddd");
    text["componentPath"] = json!("/Card");
    objects
}

fn detailed_file() -> Value {
    file(12, detailed_objects())
}

fn get_shape_with(http: &Arc<RecordingHttp>, shape_id: &str, include: Value) -> Value {
    support::dispatcher(Arc::clone(http)).call(
        "penpot_get_shape",
        &json!({ "fileId": FILE_ID, "shapeId": shape_id, "include": include }),
        &json!({}),
        None,
    )
}

#[test]
fn get_shape_detail_text_answers_the_bounded_text_projection() {
    let http = Arc::new(RecordingHttp::ok(detailed_file()));
    let result = get_shape_with(&http, TEXT_ID, json!(["text"]));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    let shape = &payload["shape"];
    let text = &shape["text"];
    assert_eq!(text["text"], json!("Hello world\nSecond line"));
    assert_eq!(text["paragraphs"], json!(2));
    assert_eq!(text["textTruncated"], json!(false));
    assert_eq!(text["fontFamily"], json!("sourcesanspro"));
    assert_eq!(text["fontSize"], json!("20"));
    assert_eq!(text["fontWeight"], json!("600"));
    assert_eq!(text["lineHeight"], json!("1.2"));
    // The compact projection stays: identity and placement travel along.
    assert_eq!(shape["id"], json!(TEXT_ID));
    assert_eq!(shape["x"], json!(1));
    let rendered = support::text_of(&result);
    assert!(!rendered.contains("fills"), "only text was asked for: {rendered}");
    assert!(!rendered.contains("component"), "only text was asked for: {rendered}");
}

#[test]
fn get_shape_detail_text_is_null_for_a_shape_without_content() {
    let http = Arc::new(RecordingHttp::ok(plain_file(12)));
    let result = get_shape_with(&http, RECT_ID, json!(["text"]));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["shape"]["text"], Value::Null);
    assert_eq!(payload["shape"]["id"], json!(RECT_ID));
}

#[test]
fn get_shape_detail_text_bounds_a_long_text_and_flags_the_cut() {
    let mut objects = detailed_objects();
    let long = "x".repeat(5000);
    objects
        .as_object_mut()
        .expect("objects map")
        .get_mut(TEXT_ID)
        .expect("text object")["content"] = json!({
            "type": "root",
            "children": [{
                "type": "paragraph-set",
                "children": [{
                    "type": "paragraph", "fontFamily": "sourcesanspro",
                    "children": [{ "type": "text", "text": long }]
                }]
            }]
        });
    let http = Arc::new(RecordingHttp::ok(file(12, objects)));
    let result = get_shape_with(&http, TEXT_ID, json!(["text"]));
    let payload = payload(&result);
    let text = &payload["shape"]["text"];
    assert_eq!(text["textTruncated"], json!(true));
    assert_eq!(
        text["text"].as_str().map(|value| value.chars().count()),
        Some(2000),
        "the text projection is bounded"
    );
}

#[test]
fn get_shape_detail_fills_answers_fills_and_strokes() {
    let http = Arc::new(RecordingHttp::ok(detailed_file()));
    let result = get_shape_with(&http, TEXT_ID, json!(["fills"]));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    let shape = &payload["shape"];
    assert_eq!(shape["fills"][0]["fill-color"], json!("#f2f4f7"));
    assert_eq!(shape["fills"][0]["fill-opacity"], json!(1));
    assert_eq!(shape["strokes"], json!([]));
    assert!(
        !shape.as_object().expect("shape object").contains_key("text"),
        "text was not asked for"
    );
}

#[test]
fn get_shape_detail_component_answers_the_instance_flags() {
    let http = Arc::new(RecordingHttp::ok(detailed_file()));
    let result = get_shape_with(&http, TEXT_ID, json!(["component"]));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let detail_payload = payload(&result);
    let component = &detail_payload["shape"]["component"];
    assert_eq!(component["componentRoot"], json!(true));
    assert_eq!(component["mainInstance"], json!(true));
    assert_eq!(
        component["componentId"],
        json!("cccccccc-cccc-4ccc-8ccc-cccccccccccc")
    );
    assert_eq!(
        component["componentFile"],
        json!("dddddddd-dddd-4ddd-8ddd-dddddddddddd")
    );
    assert_eq!(component["componentPath"], json!("/Card"));

    // A shape without component flags answers the same keys as null.
    let plain = Arc::new(RecordingHttp::ok(plain_file(12)));
    let result = get_shape_with(&plain, RECT_ID, json!(["component"]));
    let plain_payload = payload(&result);
    let component = &plain_payload["shape"]["component"];
    assert_eq!(component["componentRoot"], Value::Null);
    assert_eq!(component["componentId"], Value::Null);
    assert_eq!(component["mainInstance"], Value::Null);
}

#[test]
fn get_shape_detail_combines_several_includes_and_sends_no_extra_request() {
    let http = Arc::new(RecordingHttp::ok(detailed_file()));
    let result = get_shape_with(&http, TEXT_ID, json!(["text", "fills"]));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["shape"]["text"]["paragraphs"], json!(2));
    assert_eq!(payload["shape"]["fills"][0]["fill-color"], json!("#f2f4f7"));
    assert!(
        !payload["shape"]
            .as_object()
            .expect("shape object")
            .contains_key("component"),
        "component was not asked for"
    );
    assert_eq!(http.calls().len(), 1, "one get-file answers the detail");
}

#[test]
fn get_shape_detail_rejects_an_unknown_include_value_without_a_request() {
    let http = Arc::new(RecordingHttp::ok(detailed_file()));
    let result = get_shape_with(&http, TEXT_ID, json!(["text", "shadow"]));
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("shadow"), "the rejected value is named: {text}");
    assert!(
        text.contains("text") && text.contains("fills") && text.contains("component"),
        "the allowed values are named: {text}"
    );
    assert!(http.calls().is_empty(), "a rejected call reads nothing");
}

#[test]
fn get_shape_detail_empty_include_counts_as_absent() {
    let http = Arc::new(RecordingHttp::ok(detailed_file()));
    let result = get_shape_with(&http, TEXT_ID, json!([]));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    let shape = payload["shape"].as_object().expect("shape object");
    assert!(!shape.contains_key("text"), "empty include stays compact");
    assert!(!shape.contains_key("fills"));
    assert!(!shape.contains_key("component"));
}
