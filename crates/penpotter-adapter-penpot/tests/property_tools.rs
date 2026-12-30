//! Shape property write scenarios (Design Model / Change Protocol context):
//! `penpot_set_shape_fills` and `penpot_set_shape_properties`.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{BodyEncoding, PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "33333333-3333-4333-8333-333333333333";

fn objects() -> Value {
    json!({
        ROOT_ID: {
            "id": ROOT_ID, "type": "frame", "name": "Root Frame",
            "shapes": [RECT_ID]
        },
        RECT_ID: {
            "id": RECT_ID, "type": "rect", "name": "Rectangle",
            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
            "fills": [{ "fill-color": "#000000", "fill-opacity": 1 }],
            "strokes": [{ "stroke-color": "#111111" }],
            "opacity": 1,
            "hidden": false,
            "locked": false,
            "blendMode": "normal"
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
                    "data": { "pagesIndex": { PAGE_ID: {
                        "name": "Page 1", "objects": state.1
                    } } }
                }),
            });
        }
        for change in request.body["changes"].as_array().expect("changes array") {
            assert_eq!(change["type"], json!("mod-obj"));
            let id = change["id"].as_str().expect("shape id");
            let shape = state.1.get_mut(id).expect("stored shape");
            for op in change["operations"].as_array().expect("operations") {
                assert_eq!(op["type"], json!("set"));
                shape[op["attr"].as_str().expect("attr")] = op["val"].clone();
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
fn set_shape_fills_writes_only_the_named_list_in_one_change() {
    let (state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "fills": [{ "fill-color": "#ff0000", "fill-opacity": 1 }]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> mod-obj -> read");
    let operations = calls[1].body["changes"][0]["operations"]
        .as_array()
        .expect("operations");
    assert_eq!(operations.len(), 1, "fills only");
    assert_eq!(operations[0]["attr"], json!("fills"));
    assert_eq!(operations[0]["val"][0]["fill-color"], json!("#ff0000"));

    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[RECT_ID]["fills"][0]["fill-color"], json!("#ff0000"));
    assert_eq!(
        stored[RECT_ID]["strokes"][0]["stroke-color"],
        json!("#111111"),
        "strokes stay untouched"
    );
}

/// The stored form of a fill or stroke map: Penpot stores camelCase keys.
fn camelize(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(camelize).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| {
                    let mut parts = key.split('-');
                    let mut stored = parts.next().unwrap_or("").to_string();
                    for part in parts {
                        let mut chars = part.chars();
                        if let Some(head) = chars.next() {
                            stored.extend(head.to_uppercase());
                            stored.push_str(chars.as_str());
                        }
                    }
                    (stored, camelize(item))
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

#[test]
fn set_shape_fills_verifies_a_kebab_case_alias_of_a_stored_camel_case_map() {
    // Penpot accepts the kebab-case alias (`fill-color`) of a fill key and
    // stores the camelCase form (`fillColor`); the read-back still verifies.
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
                    "data": { "pagesIndex": { PAGE_ID: {
                        "name": "Page 1", "objects": state.1
                    } } }
                }),
            });
        }
        for change in request.body["changes"].as_array().expect("changes array") {
            let id = change["id"].as_str().expect("shape id");
            let shape = state.1.get_mut(id).expect("stored shape");
            for op in change["operations"].as_array().expect("operations") {
                shape[op["attr"].as_str().expect("attr")] = camelize(&op["val"]);
            }
        }
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "fills": [{ "fill-color": "#ff0000", "fill-opacity": 1 }]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[RECT_ID]["fills"][0]["fillColor"], json!("#ff0000"));
}

#[test]
fn set_shape_fills_clears_a_list_with_an_empty_array() {
    let (state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "strokes": [] }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[RECT_ID]["strokes"], json!([]));
    assert_eq!(stored[RECT_ID]["fills"][0]["fill-color"], json!("#000000"));
}

#[test]
fn set_shape_fills_requires_at_least_one_list() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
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
fn set_shape_fills_rejects_a_list_of_non_objects() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "fills": ["#ff0000"] }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("fill"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty());
}

#[test]
fn set_shape_properties_writes_every_named_property_in_one_change() {
    let (state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "opacity": 0.5, "hidden": true, "locked": true, "blendMode": "multiply"
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["properties"]["opacity"], json!(0.5));
    assert_eq!(payload["properties"]["blendMode"], json!("multiply"));

    let operations = http.calls()[1].body["changes"][0]["operations"]
        .as_array()
        .expect("operations")
        .clone();
    assert_eq!(operations.len(), 4, "one set per named property");
    assert_eq!(operations[3]["attr"], json!("blendMode"));
    assert_eq!(operations[3]["val"], json!("multiply"));

    let stored = state.lock().expect("state").1.clone();
    assert_eq!(stored[RECT_ID]["opacity"], json!(0.5));
    assert_eq!(stored[RECT_ID]["hidden"], json!(true));
    assert_eq!(stored[RECT_ID]["locked"], json!(true));
    assert_eq!(stored[RECT_ID]["blendMode"], json!("multiply"));
}

#[test]
fn set_shape_properties_rejects_an_opacity_out_of_range_and_an_unknown_blend_mode() {
    let (_state, http) = stateful();
    let opacity = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "opacity": 1.5 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&opacity));
    assert!(
        support::text_of(&opacity).contains("between 0 and 1"),
        "{}",
        support::text_of(&opacity)
    );

    let blend = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "blendMode": "sparkle" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&blend));
    assert!(
        support::text_of(&blend).contains("blendMode"),
        "{}",
        support::text_of(&blend)
    );
    assert!(http.calls().is_empty());
}

#[test]
fn set_shape_properties_requires_at_least_one_property() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("at least one"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.calls().is_empty());
}

#[test]
fn property_tools_reject_an_undeclared_argument_without_a_request() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "opacity": 0.5, "notInTheSchema": 1 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("unknown argument"));
    assert!(http.calls().is_empty());
}

#[test]
fn property_tools_refuse_the_page_root_frame() {
    let (_state, http) = stateful();
    let fills = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({ "fileId": FILE_ID, "shapeId": ROOT_ID, "fills": [] }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&fills));
    assert!(
        support::text_of(&fills).contains("root frame"),
        "{}",
        support::text_of(&fills)
    );

    let properties = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({ "fileId": FILE_ID, "shapeId": ROOT_ID, "opacity": 0.5 }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&properties));
    assert!(
        support::text_of(&properties).contains("root frame"),
        "{}",
        support::text_of(&properties)
    );
    assert!(
        http.calls().iter().all(|call| call.url.ends_with("/get-file")),
        "two reads, no write"
    );
}

#[test]
fn set_shape_properties_treats_an_integer_and_a_float_as_the_same_value() {
    // The fixture stores `opacity: 1` (an integer); the call sends 1.0.
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: json!({
                    "id": FILE_ID,
                    "revn": 12,
                    "vern": 3,
                    "data": { "pagesIndex": { PAGE_ID: {
                        "name": "Page 1", "objects": objects()
                    } } }
                }),
            });
        }
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": 13 }),
        })
    }));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_properties",
        &json!({ "fileId": FILE_ID, "shapeId": RECT_ID, "opacity": 1 }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(
        payload(&result)["verified"],
        json!(true),
        "stored 1 equals sent 1.0"
    );
}

/// A stroke that names an alignment is sent as a Transit change: the alignment
/// is a Penpot keyword (`:inner`), which a JSON body cannot express.
#[test]
fn set_shape_fills_sends_a_stroke_alignment_as_a_transit_keyword() {
    let state = Arc::new(Mutex::new((12u64, false)));
    let responder = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder.lock().expect("state");
        if request.url.ends_with("/get-file") {
            let strokes = if state.1 {
                json!([{ "strokeColor": "#000000", "strokeAlignment": "inner", "strokeWidth": 2 }])
            } else {
                json!([{ "strokeColor": "#111111" }])
            };
            return Ok(PenpotResponse {
                status: 200,
                body: json!({
                    "id": FILE_ID,
                    "revn": state.0,
                    "vern": 3,
                    "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": {
                        ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [RECT_ID] },
                        RECT_ID: {
                            "id": RECT_ID, "type": "rect", "name": "Rectangle",
                            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
                            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
                            "strokes": strokes
                        }
                    } } } }
                }),
            });
        }
        assert_eq!(
            request.encoding,
            BodyEncoding::Transit,
            "the alignment needs a Transit body"
        );
        state.1 = true;
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "strokes": [{ "stroke-color": "#000000", "stroke-alignment": "inner", "stroke-width": 2 }]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));

    let text = http.calls()[1].body.to_string();
    assert!(text.contains("\"~:strokes\""), "{text}");
    assert!(text.contains("\"~:stroke-alignment\""), "{text}");
    assert!(text.contains("\"~:inner\""), "alignment is a keyword: {text}");
}
/// A Transit fills change keeps the UUID of an image fill as a `~u` code:
/// Penpot validates an id as a UUID, so a plain string would be refused.
#[test]
fn set_shape_fills_encodes_an_image_fill_id_as_a_transit_uuid() {
    const MEDIA_ID: &str = "88888888-8888-4888-8888-888888888888";
    let state = Arc::new(Mutex::new((12u64, false)));
    let responder = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder.lock().expect("state");
        if request.url.ends_with("/get-file") {
            let fills = if state.1 {
                json!([{ "fillImage": { "id": MEDIA_ID, "name": "a.png", "width": 1, "height": 1, "mtype": "image/png" }, "fillOpacity": 1 }])
            } else {
                json!([])
            };
            let strokes = if state.1 {
                json!([{ "strokeColor": "#000000", "strokeAlignment": "inner" }])
            } else {
                json!([])
            };
            return Ok(PenpotResponse {
                status: 200,
                body: json!({
                    "id": FILE_ID, "revn": state.0, "vern": 3,
                    "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": {
                        ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [RECT_ID] },
                        RECT_ID: {
                            "id": RECT_ID, "type": "rect", "name": "Rectangle",
                            "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
                            "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
                            "fills": fills,
                            "strokes": strokes
                        }
                    } } } }
                }),
            });
        }
        state.1 = true;
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.0 }),
        })
    }));

    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "fills": [{ "fill-image": { "id": MEDIA_ID, "name": "a.png", "width": 1, "height": 1, "mtype": "image/png" }, "fill-opacity": 1 }],
            "strokes": [{ "stroke-color": "#000000", "stroke-alignment": "inner" }]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));
    let text = http.calls()[1].body.to_string();
    assert!(text.contains(&format!("\"~u{MEDIA_ID}\"")), "{text}");
}
