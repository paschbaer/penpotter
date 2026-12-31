//! Keyword-typed fill/stroke enum scenarios: Penpot's closed
//! `StrokeAttrs`/`FillAttrs` sets are validated locally and their values
//! travel as Transit keywords.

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

fn rect(fills: Value, strokes: Value) -> Value {
    json!({
        "id": RECT_ID, "type": "rect", "name": "Rectangle",
        "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
        "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0,
        "fills": fills, "strokes": strokes
    })
}

fn file(revn: u64, shape: Value) -> Value {
    json!({
        "id": FILE_ID, "revn": revn, "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": {
            ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [RECT_ID] },
            RECT_ID: shape
        } } } }
    })
}

/// A responder whose first `get-file` answers `before` and every later read
/// answers `after`; the `update-file` only bumps the revision.
fn sequence(before: Value, after: Value) -> Arc<RecordingHttp> {
    let reads = Arc::new(Mutex::new(0u32));
    let responder_reads = Arc::clone(&reads);
    Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            let mut seen = responder_reads.lock().expect("reads");
            let body = if *seen == 0 {
                file(12, before.clone())
            } else {
                file(13, after.clone())
            };
            *seen += 1;
            return Ok(PenpotResponse { status: 200, body });
        }
        Ok(PenpotResponse { status: 200, body: json!({ "revn": 13 }) })
    }))
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn set_shape_fills_sends_stroke_style_and_caps_as_transit_keywords() {
    let before = rect(json!([]), json!([{ "strokeColor": "#111111" }]));
    let after = rect(
        json!([]),
        json!([{
            "strokeColor": "#000000", "strokeStyle": "dashed",
            "strokeCapStart": "round", "strokeCapEnd": "square-marker"
        }]),
    );
    let http = sequence(before, after);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "strokes": [{
                "stroke-color": "#000000",
                "stroke-style": "dashed",
                "stroke-cap-start": "round",
                "stroke-cap-end": "square-marker"
            }]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));

    let calls = http.calls();
    assert_eq!(calls[1].encoding, BodyEncoding::Transit);
    let text = calls[1].body.to_string();
    for needle in [
        "\"~:stroke-style\"",
        "\"~:dashed\"",
        "\"~:stroke-cap-start\"",
        "\"~:round\"",
        "\"~:stroke-cap-end\"",
        "\"~:square-marker\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
}

#[test]
fn set_shape_fills_sends_a_gradient_type_as_a_transit_keyword() {
    let before = rect(json!([]), json!([]));
    let after = rect(
        json!([{
            "fillColorGradient": {
                "type": "linear",
                "startX": 0, "startY": 0, "endX": 10, "endY": 0, "width": 1,
                "stops": [
                    { "color": "#000000", "offset": 0 },
                    { "color": "#ffffff", "offset": 1 }
                ]
            },
            "fillOpacity": 1
        }]),
        json!([]),
    );
    let http = sequence(before, after);
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "fills": [{
                "fill-color-gradient": {
                    "type": "linear",
                    "start-x": 0, "start-y": 0, "end-x": 10, "end-y": 0, "width": 1,
                    "stops": [
                        { "color": "#000000", "offset": 0 },
                        { "color": "#ffffff", "offset": 1 }
                    ]
                },
                "fill-opacity": 1
            }]
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(payload(&result)["verified"], json!(true));

    let calls = http.calls();
    assert_eq!(calls[1].encoding, BodyEncoding::Transit);
    let text = calls[1].body.to_string();
    for needle in ["\"~:fill-color-gradient\"", "\"~:type\"", "\"~:linear\""] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
    assert!(
        text.contains("\"#000000\""),
        "a stop colour stays a string: {text}"
    );
}

#[test]
fn set_shape_fills_rejects_an_invalid_keyword_enum_without_a_request() {
    let http = Arc::new(RecordingHttp::ok(json!({ "revn": 13 })));
    for (key, value) in [
        ("stroke-alignment", "nonsense"),
        ("stroke-style", "wavy"),
        ("stroke-cap-start", "butt"),
    ] {
        let mut stroke = serde_json::Map::new();
        stroke.insert("stroke-color".to_string(), json!("#000000"));
        stroke.insert(key.to_string(), json!(value));
        let result = support::dispatcher(Arc::clone(&http)).call(
            "penpot_set_shape_fills",
            &json!({
                "fileId": FILE_ID, "shapeId": RECT_ID,
                "strokes": [Value::Object(stroke)]
            }),
            &json!({}),
            None,
        );
        assert!(support::is_error(&result), "{key} {value} must be refused");
        let text = support::text_of(&result);
        assert!(text.contains("contract.invalid_arguments"), "{text}");
        assert!(text.contains(key), "{text}");
        assert!(text.contains(value), "{text}");
    }

    let gradient = support::dispatcher(Arc::clone(&http)).call(
        "penpot_set_shape_fills",
        &json!({
            "fileId": FILE_ID, "shapeId": RECT_ID,
            "fills": [{ "fill-color-gradient": { "type": "conic", "stops": [] } }]
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&gradient));
    assert!(
        support::text_of(&gradient).contains("fill-color-gradient.type"),
        "{}",
        support::text_of(&gradient)
    );
    assert!(http.calls().is_empty(), "no request before the local validation");
}
