//! Catalog/mapper drift guard: the advertised `inputSchema` of every `penpot_*`
//! tool must match what the argument mapper accepts — same property names, the
//! declared `required` keys, and the same `name` limits.

mod support;

use std::sync::Arc;

use penpotter_adapter_penpot::library;
use penpotter_adapter_penpot::registry;
use penpotter_adapter_penpot::rpc::PenpotCommand;
use penpotter_adapter_penpot::shapes;
use penpotter_adapter_penpot::{PenpotDispatcher, PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Map, Value};

use support::RecordingHttp;

fn catalog() -> Vec<Value> {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-fixtures/tool-catalog.json"
    ))
    .expect("catalog fixture readable");
    let parsed: Value = serde_json::from_str(&raw).expect("catalog fixture is json");
    parsed.as_array().expect("catalog is an array").clone()
}

/// Every advertised `penpot_*` tool: the RPC-backed ones and every composite
/// module of the registry (shape tools, library reader, write packages).
fn penpot_entries() -> Vec<Value> {
    catalog()
        .into_iter()
        .filter(|entry| {
            entry["name"]
                .as_str()
                .map(|name| {
                    PenpotCommand::from_tool_name(name).is_some() || registry::is_tool(name)
                })
                .unwrap_or(false)
        })
        .collect()
}

/// The id sample: a well-formed UUID, because the change protocol turns ids
/// into Transit `~u` codes and rejects anything else.
const SAMPLE_ID: &str = "11111111-1111-4111-8111-111111111111";

/// The shape id sample: a childless text leaf, so a deleting tool may address
/// it (the page id itself is refused as root frame) and the text tools find a
/// text shape with a content tree.
const SAMPLE_SHAPE_ID: &str = "22222222-2222-4222-8222-222222222222";

/// The second, empty page: a file needs more than one page for the page
/// delete guard, and the delete tool samples it as its page id.
const SAMPLE_PAGE_TWO: &str = "33333333-3333-4333-8333-333333333333";

/// The second leaf beside [`SAMPLE_SHAPE_ID`]: grouping needs two shapes that
/// share one parent.
const SAMPLE_LEAF_TWO: &str = "44000000-4444-4444-8444-444444444444";

/// A readable `get-file` answer whose page id, root frame id and shape id are
/// the samples, so the tools can run on their sampled arguments. Page one is
/// an empty page with its root frame; the leaf is unrotated, its box differs
/// from the sampled numbers, and it carries a content tree.
fn fake_file() -> Value {
    let content = json!({
        "id": "55555555-5555-4555-8555-555555555555",
        "type": "root",
        "children": [{ "type": "paragraph-set", "children": [{
            "type": "paragraph", "fontFamily": "sourcesanspro",
            "fontSize": "14", "fontWeight": "400",
            "children": [{ "type": "text", "text": "Leaf text" }]
        }] }]
    });
    let leaf = json!({
        "id": SAMPLE_SHAPE_ID, "type": "text", "name": "Leaf",
        "pageId": SAMPLE_ID, "parentId": SAMPLE_ID, "frameId": SAMPLE_ID,
        "x": 10, "y": 10, "width": 10, "height": 10, "rotation": 0,
        "selrect": { "x": 10, "y": 10, "width": 10, "height": 10,
                     "x1": 10, "y1": 10, "x2": 20, "y2": 20 },
        "content": content
    });
    let page_one = json!({ "name": "Page 1", "objects": {
        SAMPLE_ID: {
            "id": SAMPLE_ID, "type": "frame", "name": "Frame",
            "x": 10, "y": 10, "width": 10, "height": 10, "rotation": 0,
            "shapes": [SAMPLE_SHAPE_ID, SAMPLE_LEAF_TWO],
            "selrect": { "x": 10, "y": 10, "width": 10, "height": 10,
                         "x1": 10, "y1": 10, "x2": 20, "y2": 20 }
        },
        SAMPLE_SHAPE_ID: leaf,
        SAMPLE_LEAF_TWO: {
            "id": SAMPLE_LEAF_TWO, "type": "rect", "name": "Second leaf",
            "pageId": SAMPLE_ID, "parentId": SAMPLE_ID, "frameId": SAMPLE_ID,
            "x": 30, "y": 10, "width": 10, "height": 10, "rotation": 0,
            "selrect": { "x": 30, "y": 10, "width": 10, "height": 10,
                         "x1": 30, "y1": 10, "x2": 40, "y2": 20 }
        }
    } });
    let page_two = json!({ "name": "Page 2", "objects": {} });
    json!({
        "id": SAMPLE_ID,
        "revn": 12,
        "vern": 3,
        "data": { "pagesIndex": { SAMPLE_ID: page_one, SAMPLE_PAGE_TWO: page_two } }
    })
}

/// A transport that answers `get-file` with [`fake_file`] and every other RPC
/// with a bare revision, the same shape the tool tests use.
fn transport() -> Arc<RecordingHttp> {
    Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        let body = if request.url.ends_with("/get-file") {
            fake_file()
        } else {
            json!({ "revn": 13 })
        };
        Ok(PenpotResponse { status: 200, body })
    }))
}

/// A schema-conformant value for one declared property. `*Id` properties get
/// [`SAMPLE_ID`] (and `shapeId` gets [`SAMPLE_SHAPE_ID`]): the catalog declares
/// them as plain strings, the change protocol requires UUIDs, and the page id
/// must not double as the shape id (it is the root frame, which cannot be
/// deleted).
fn sample(name: &str, property: &Value) -> Value {
    if name == "shapeId" {
        return json!(SAMPLE_SHAPE_ID);
    }
    // A media type has a strict shape: the image tool refuses anything else.
    if name == "mimeType" {
        return json!("image/png");
    }
    if name.ends_with("Id") {
        return json!(SAMPLE_ID);
    }
    match property["type"].as_str() {
        Some("boolean") => json!(true),
        Some("integer") => json!(1),
        Some("number") => json!(0.5),
        Some("array") => match property["items"]["enum"]
            .as_array()
            .and_then(|values| values.first())
        {
            Some(first) => json!([first]),
            // Without an enum a string item is sampled as a value, so the
            // mapper is really exercised; other item types stay empty.
            None if property["items"]["type"] == json!("string") => json!(["value-1"]),
            // A list of objects is sampled with one empty object, so the
            // object-item path is exercised instead of only the clear path.
            None if property["items"]["type"] == json!("object") => json!([{}]),
            None => json!([]),
        },
        // A scalar enum is sampled with its first allowed value; every other
        // property (string, untyped JSON) gets a plain string.
        _ => match property["enum"].as_array().and_then(|values| values.first()) {
            Some(first) => first.clone(),
            None => json!("value-1"),
        },
    }
}

fn args_from_schema(entry: &Value) -> Value {
    let mut args = Map::new();
    if let Some(properties) = entry["inputSchema"]["properties"].as_object() {
        for (name, schema) in properties {
            args.insert(name.clone(), sample(name, schema));
        }
    }
    // Deleting a page needs an empty page to exercise the mapper: the sampled
    // page id is the page that carries the leaf, so the delete tool gets the
    // second, empty page instead.
    if entry["name"] == json!("penpot_delete_page") {
        args.insert("pageId".to_string(), json!(SAMPLE_PAGE_TWO));
    }
    // Grouping needs two shapes that share one parent: the two leaves do.
    if entry["name"] == json!("penpot_create_group") {
        args.insert(
            "shapeIds".to_string(),
            json!([SAMPLE_SHAPE_ID, SAMPLE_LEAF_TWO]),
        );
    }
    Value::Object(args)
}

fn call(dispatcher: &PenpotDispatcher, name: &str, args: &Value) -> Value {
    dispatcher.call(name, args, &json!({}), None)
}

#[test]
fn every_advertised_property_is_accepted_by_the_mapper() {
    for entry in penpot_entries() {
        let name = entry["name"].as_str().expect("tool name");
        let http = transport();
        let dispatcher = support::dispatcher(Arc::clone(&http));

        let result = call(&dispatcher, name, &args_from_schema(&entry));

        assert!(
            !support::is_error(&result),
            "{name} rejected its own advertised arguments: {}",
            support::text_of(&result)
        );
        assert!(!http.calls().is_empty(), "{name} made no request");
    }
}

#[test]
fn an_undeclared_argument_is_rejected_for_every_tool() {
    for entry in penpot_entries() {
        let name = entry["name"].as_str().expect("tool name");
        let http = Arc::new(RecordingHttp::ok(json!({})));
        let dispatcher = support::dispatcher(Arc::clone(&http));
        let mut args = args_from_schema(&entry);
        args["notInTheSchema"] = json!("x");

        let result = call(&dispatcher, name, &args);

        assert!(
            support::is_error(&result),
            "{name} accepted an undeclared argument"
        );
        assert!(
            support::text_of(&result).contains("contract.invalid_arguments"),
            "{name}: {}",
            support::text_of(&result)
        );
        assert!(http.calls().is_empty(), "{name} called the transport");
    }
}

#[test]
fn the_declared_required_keys_are_exactly_what_the_mapper_requires() {
    for entry in penpot_entries() {
        let name = entry["name"].as_str().expect("tool name");
        let required: Vec<String> = entry["inputSchema"]["required"]
            .as_array()
            .map(|keys| {
                keys.iter()
                    .map(|key| key.as_str().expect("required key").to_string())
                    .collect()
            })
            .unwrap_or_default();

        let properties = entry["inputSchema"]["properties"]
            .as_object()
            .expect("properties object");
        for key in &required {
            assert!(
                properties.contains_key(key),
                "{name} requires {key} without declaring it"
            );
        }

        // Dropping one required key at a time must fail; dropping optional keys
        // must still succeed.
        for (key, schema) in properties {
            let mut args = args_from_schema(&entry);
            args.as_object_mut().expect("object").remove(key);
            let http = transport();
            let dispatcher = support::dispatcher(Arc::clone(&http));
            let result = call(&dispatcher, name, &args);
            let ok = !support::is_error(&result);
            let must_fail = required.contains(key);
            assert_eq!(
                ok, !must_fail,
                "{name}: dropping {key} (schema type {}) gave {}",
                schema["type"],
                support::text_of(&result)
            );
        }
    }
}

#[test]
fn the_name_limits_match_the_mapper_constant() {
    let mut checked = 0;
    for entry in penpot_entries() {
        let name = entry["name"].as_str().expect("tool name");
        let Some(schema) = entry["inputSchema"]["properties"].get("name") else {
            continue;
        };
        checked += 1;
        assert_eq!(
            schema["maxLength"],
            json!(penpotter_adapter_penpot::NAME_MAX_CHARS),
            "{name} declares a different name length limit"
        );
        assert_eq!(schema["minLength"], json!(1), "{name} minLength");
    }
    assert!(checked >= 3, "expected name-bearing tools, saw {checked}");
}

/// Every enum value a schema advertises — a scalar `enum` or the `items.enum`
/// of an array property — must be accepted by the mapper. Sampling only the
/// first value would miss an advertised value the tool rejects.
#[test]
fn every_advertised_enum_value_is_accepted_by_the_mapper() {
    let mut checked = 0;
    for entry in penpot_entries() {
        let name = entry["name"].as_str().expect("tool name");
        let properties = entry["inputSchema"]["properties"]
            .as_object()
            .expect("properties object");
        for (property, schema) in properties {
            let is_array = schema["type"] == json!("array");
            let values: Vec<Value> = schema["enum"]
                .as_array()
                .or_else(|| schema["items"]["enum"].as_array())
                .cloned()
                .unwrap_or_default();
            for value in values {
                checked += 1;
                let mut args = args_from_schema(&entry);
                args[property] = if is_array { json!([value]) } else { value };
                let http = transport();
                let dispatcher = support::dispatcher(Arc::clone(&http));
                let result = call(&dispatcher, name, &args);
                assert!(
                    !support::is_error(&result),
                    "{name} rejected the advertised {property} value: {}",
                    support::text_of(&result)
                );
            }
        }
    }
    assert!(
        checked >= 7,
        "expected the enum properties of both tools, saw {checked}"
    );
}

/// The `limit` contract of the catalog matches the mapper constants: `minimum`
/// 1 and `maximum` the module's cap.
#[test]
fn the_catalog_limit_schema_matches_the_mapper_constants() {
    let caps = [
        ("penpot_list_shapes", shapes::MAX_LIMIT),
        ("penpot_list_library", library::MAX_LIMIT),
    ];
    for (tool, max) in caps {
        let entry = catalog()
            .into_iter()
            .find(|entry| entry["name"] == json!(tool))
            .unwrap_or_else(|| panic!("{tool} in the catalog"));
        let limit = &entry["inputSchema"]["properties"]["limit"];
        assert_eq!(limit["maximum"], json!(max), "{tool} maximum");
        assert_eq!(limit["minimum"], json!(1), "{tool} minimum");
        assert_eq!(limit["type"], json!("integer"), "{tool} type");
    }
}
