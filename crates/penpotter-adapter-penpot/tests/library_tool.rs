//! `penpot_list_library` scenarios: the library metadata (colors, typographies,
//! components, token sets) of one file, projected and bounded from the same
//! `get-file` answer the shape tools read.

mod support;

use std::sync::Arc;

use penpotter_core::ToolDispatcher;
use serde_json::{json, Map, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const COLOR_A: &str = "aaaa0000-0000-4000-8000-000000000001";
const COLOR_B: &str = "aaaa0000-0000-4000-8000-000000000002";
const COMPONENT_ID: &str = "bbbb0000-0000-4000-8000-000000000001";
const TOKEN_VALUE_MARKER: &str = "TOKEN-VALUE-MARKER";

/// A file answer with two colors, one component, token sets and no
/// `typographies` key — the shape a real Penpot answer has.
fn library_file() -> Value {
    json!({
        "id": FILE_ID,
        "revn": 12,
        "vern": 3,
        "data": {
            "pagesIndex": {},
            "colors": {
                COLOR_A: {
                    "id": COLOR_A, "name": "brand", "path": "/brand",
                    "color": "#112233", "opacity": 1
                },
                COLOR_B: {
                    "id": COLOR_B, "name": "surface", "path": "/surface",
                    "color": "#fafafa", "opacity": 0.5
                }
            },
            "components": {
                COMPONENT_ID: {
                    "id": COMPONENT_ID, "name": "Button", "path": "/Button",
                    "objects": ["x", "y"]
                }
            },
            "tokensStatus": { "activeThemeIds": [], "activeThemes": [] },
            "tokensLib": {
                "color": {
                    "primitive": { "brand": { "value": TOKEN_VALUE_MARKER } },
                    "semantic": {
                        "surface": { "value": TOKEN_VALUE_MARKER },
                        "border": { "value": TOKEN_VALUE_MARKER }
                    }
                }
            }
        }
    })
}

fn call(http: &Arc<RecordingHttp>, args: Value) -> Value {
    support::dispatcher(Arc::clone(http)).call("penpot_list_library", &args, &json!({}), None)
}

fn payload_of(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn library_answers_every_section_the_file_carries() {
    let http = Arc::new(RecordingHttp::ok(library_file()));
    let result = call(&http, json!({ "fileId": FILE_ID }));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    assert_eq!(payload["fileId"], json!(FILE_ID));
    assert_eq!(payload["revn"], json!(12));

    let colors = &payload["colors"];
    assert_eq!(colors["count"], json!(2));
    assert_eq!(colors["returned"], json!(2));
    assert_eq!(colors["truncated"], json!(false));
    assert_eq!(colors["items"][0]["id"], json!(COLOR_A));
    assert_eq!(colors["items"][0]["name"], json!("brand"));
    assert_eq!(colors["items"][0]["path"], json!("/brand"));
    assert_eq!(colors["items"][0]["color"], json!("#112233"));
    assert_eq!(colors["items"][0]["opacity"], json!(1));
    assert_eq!(colors["items"][1]["name"], json!("surface"));

    // The file carries no `typographies` key: an empty section, not an error.
    let typographies = &payload["typographies"];
    assert_eq!(typographies["count"], json!(0));
    assert_eq!(typographies["returned"], json!(0));
    assert_eq!(typographies["items"], json!([]));

    let components = &payload["components"];
    assert_eq!(components["count"], json!(1));
    assert_eq!(components["items"][0]["id"], json!(COMPONENT_ID));
    assert_eq!(components["items"][0]["name"], json!("Button"));
    assert_eq!(components["items"][0]["path"], json!("/Button"));

    let tokens = &payload["tokens"];
    assert_eq!(tokens["status"]["activeThemeIds"], json!([]));
    let sets = &tokens["sets"];
    assert_eq!(sets["count"], json!(2));
    assert_eq!(sets["returned"], json!(2));
    assert_eq!(
        sets["items"][0],
        json!({ "type": "color", "set": "primitive", "count": 1 })
    );
    assert_eq!(
        sets["items"][1],
        json!({ "type": "color", "set": "semantic", "count": 2 })
    );

    let rendered = support::text_of(&result);
    assert!(
        !rendered.contains(TOKEN_VALUE_MARKER),
        "the tokens section summarises sets and never carries token values: {rendered}"
    );
    assert_eq!(http.calls().len(), 1, "one get-file answers the library");
}

#[test]
fn library_treats_a_file_without_library_keys_as_empty() {
    let bare = json!({
        "id": FILE_ID, "revn": 7, "vern": 2,
        "data": { "pagesIndex": {} }
    });
    let http = Arc::new(RecordingHttp::ok(bare));
    let result = call(&http, json!({ "fileId": FILE_ID }));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    for section in ["colors", "typographies", "components"] {
        assert_eq!(payload[section]["count"], json!(0), "{section}");
        assert_eq!(payload[section]["items"], json!([]), "{section}");
    }
    assert_eq!(payload["tokens"]["sets"]["count"], json!(0));
    assert_eq!(payload["tokens"]["status"], Value::Null);
}

#[test]
fn library_include_filter_answers_only_the_requested_sections() {
    let http = Arc::new(RecordingHttp::ok(library_file()));
    let result = call(&http, json!({ "fileId": FILE_ID, "include": ["colors"] }));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    assert_eq!(payload["colors"]["count"], json!(2));
    let sections = payload.as_object().expect("payload object");
    for absent in ["typographies", "components", "tokens"] {
        assert!(!sections.contains_key(absent), "{absent} was not asked for");
    }

    let tokens_only = call(
        &http,
        json!({ "fileId": FILE_ID, "include": ["tokens", "components"] }),
    );
    let payload = payload_of(&tokens_only);
    assert_eq!(payload["tokens"]["sets"]["count"], json!(2));
    assert_eq!(payload["components"]["count"], json!(1));
    assert!(
        !payload.as_object().expect("object").contains_key("colors"),
        "colors were not asked for"
    );
}

/// A file answer with `count` colors and nothing else.
fn colors_file(count: usize) -> Value {
    let mut colors = Map::new();
    for index in 0..count {
        let id = format!("c{index:07}");
        colors.insert(
            id.clone(),
            json!({ "id": id, "name": format!("color {index}"), "path": "/c",
                    "color": "#000000", "opacity": 1 }),
        );
    }
    json!({
        "id": FILE_ID, "revn": 12, "vern": 3,
        "data": { "pagesIndex": {}, "colors": colors }
    })
}

#[test]
fn library_defaults_to_fifty_items_per_section() {
    let http = Arc::new(RecordingHttp::ok(colors_file(60)));
    let result = call(&http, json!({ "fileId": FILE_ID, "include": ["colors"] }));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    assert_eq!(payload["colors"]["count"], json!(60));
    assert_eq!(payload["colors"]["returned"], json!(50));
    assert_eq!(payload["colors"]["truncated"], json!(true));
}

#[test]
fn library_rejects_a_section_that_is_not_an_object() {
    let file = json!({
        "id": FILE_ID, "revn": 12, "vern": 3,
        "data": { "pagesIndex": {}, "colors": "nope" }
    });
    let http = Arc::new(RecordingHttp::ok(file));
    let result = call(&http, json!({ "fileId": FILE_ID, "include": ["colors"] }));
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    assert!(support::text_of(&result).contains("upstream.protocol"));
}

#[test]
fn library_tolerates_an_unexpected_token_library() {
    // A token type that is not a map yields fewer sets instead of failing the
    // whole library answer.
    let file = json!({
        "id": FILE_ID, "revn": 12, "vern": 3,
        "data": {
            "pagesIndex": {},
            "colors": { COLOR_A: { "id": COLOR_A, "name": "brand" } },
            "tokensLib": { "color": "not a map", "spacing": { "semantic": { "gap": {} } } }
        }
    });
    let http = Arc::new(RecordingHttp::ok(file));
    let result = call(&http, json!({ "fileId": FILE_ID }));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    assert_eq!(
        payload["colors"]["count"],
        json!(1),
        "colors survive an odd token library"
    );
    assert_eq!(payload["tokens"]["sets"]["count"], json!(1));
    assert_eq!(
        payload["tokens"]["sets"]["items"][0],
        json!({ "type": "spacing", "set": "semantic", "count": 1 })
    );

    // A token library that is not a map at all yields an empty tokens section.
    let odd = json!({
        "id": FILE_ID, "revn": 12, "vern": 3,
        "data": { "pagesIndex": {}, "tokensLib": "nope" }
    });
    let http = Arc::new(RecordingHttp::ok(odd));
    let result = call(&http, json!({ "fileId": FILE_ID, "include": ["tokens"] }));
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    assert_eq!(payload["tokens"]["sets"]["count"], json!(0));
    assert_eq!(payload["tokens"]["status"], Value::Null);
}

#[test]
fn library_treats_an_empty_include_as_absent_and_collapses_duplicates() {
    let http = Arc::new(RecordingHttp::ok(library_file()));
    let empty = call(&http, json!({ "fileId": FILE_ID, "include": [] }));
    assert!(!support::is_error(&empty), "{}", support::text_of(&empty));
    let payload = payload_of(&empty);
    assert_eq!(payload["colors"]["count"], json!(2));
    assert_eq!(payload["components"]["count"], json!(1));
    assert_eq!(payload["tokens"]["sets"]["count"], json!(2));

    let duplicate = call(
        &http,
        json!({ "fileId": FILE_ID, "include": ["colors", "colors"] }),
    );
    assert!(
        !support::is_error(&duplicate),
        "{}",
        support::text_of(&duplicate)
    );
    let payload = payload_of(&duplicate);
    assert_eq!(payload["colors"]["count"], json!(2));
}

#[test]
fn library_limit_bounds_each_section_and_caps_at_two_hundred() {
    let http = Arc::new(RecordingHttp::ok(colors_file(201)));
    let result = call(
        &http,
        json!({ "fileId": FILE_ID, "include": ["colors"], "limit": 1 }),
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload_of(&result);
    assert_eq!(payload["colors"]["count"], json!(201));
    assert_eq!(payload["colors"]["returned"], json!(1));
    assert_eq!(payload["colors"]["truncated"], json!(true));

    let capped = call(
        &http,
        json!({ "fileId": FILE_ID, "include": ["colors"], "limit": 500 }),
    );
    let payload = payload_of(&capped);
    assert_eq!(
        payload["colors"]["returned"],
        json!(200),
        "a limit above the maximum is capped at 200"
    );
    assert_eq!(payload["colors"]["truncated"], json!(true));

    let zero = call(
        &http,
        json!({ "fileId": FILE_ID, "include": ["colors"], "limit": 0 }),
    );
    assert!(support::is_error(&zero), "{}", support::text_of(&zero));
    assert!(support::text_of(&zero).contains("limit must be at least 1"));
}

#[test]
fn library_rejects_an_unknown_include_value_and_an_undeclared_argument() {
    let http = Arc::new(RecordingHttp::ok(library_file()));
    let unknown = call(&http, json!({ "fileId": FILE_ID, "include": ["fonts"] }));
    assert!(support::is_error(&unknown), "{}", support::text_of(&unknown));
    let text = support::text_of(&unknown);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("fonts"), "the rejected value is named: {text}");
    assert!(
        text.contains("colors") && text.contains("tokens"),
        "the allowed values are named: {text}"
    );
    assert!(http.calls().is_empty(), "a rejected call reads nothing");

    let extra = call(
        &http,
        json!({ "fileId": FILE_ID, "notInTheSchema": "x" }),
    );
    assert!(support::is_error(&extra));
    assert!(support::text_of(&extra).contains("unknown argument"));
    assert!(http.calls().is_empty(), "a rejected call reads nothing");

    let missing = call(&http, json!({}));
    assert!(support::is_error(&missing));
    assert!(support::text_of(&missing).contains("missing required argument fileId"));
}

#[test]
fn library_reports_a_malformed_file_answer_as_a_protocol_error() {
    let http = Arc::new(RecordingHttp::ok(
        json!({ "id": FILE_ID, "revn": 12, "vern": 3 }),
    ));
    let result = call(&http, json!({ "fileId": FILE_ID }));
    assert!(support::is_error(&result), "{}", support::text_of(&result));
    assert!(
        support::text_of(&result).contains("upstream.protocol"),
        "{}",
        support::text_of(&result)
    );
}
