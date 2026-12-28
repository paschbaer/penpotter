//! Catalog/mapper drift guard: the advertised `inputSchema` of every `penpot_*`
//! tool must match what the argument mapper accepts — same property names, the
//! declared `required` keys, and the same `name` limits.

mod support;

use std::sync::Arc;

use penpotter_adapter_penpot::rpc::PenpotCommand;
use penpotter_adapter_penpot::shapes;
use penpotter_adapter_penpot::PenpotDispatcher;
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

/// Every advertised `penpot_*` tool: the RPC-backed ones and the semantic
/// shape tools (`shapes::is_tool`).
fn penpot_entries() -> Vec<Value> {
    catalog()
        .into_iter()
        .filter(|entry| {
            entry["name"]
                .as_str()
                .map(|name| {
                    PenpotCommand::from_tool_name(name).is_some() || shapes::is_tool(name)
                })
                .unwrap_or(false)
        })
        .collect()
}

/// Whether the tool is one of the semantic shape tools, which read a file
/// before they can answer and therefore need a readable fake answer.
fn is_shape_tool(name: &str) -> bool {
    shapes::is_tool(name)
}

/// A schema-conformant value for one declared property.
fn sample(property: &Value) -> Value {
    match property["type"].as_str() {
        Some("boolean") => json!(true),
        Some("integer") => json!(1),
        Some("number") => json!(2.0),
        _ => json!("value-1"),
    }
}

fn args_from_schema(entry: &Value) -> Value {
    let mut args = Map::new();
    if let Some(properties) = entry["inputSchema"]["properties"].as_object() {
        for (name, schema) in properties {
            args.insert(name.clone(), sample(schema));
        }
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
        let http = Arc::new(RecordingHttp::ok(json!({})));
        let dispatcher = support::dispatcher(Arc::clone(&http));

        let result = call(&dispatcher, name, &args_from_schema(&entry));
        let text = support::text_of(&result);

        if is_shape_tool(name) {
            // A shape tool reads the file first; the fake answer is empty, so
            // only the argument acceptance can be judged here.
            assert!(!text.contains("unknown argument"), "{name}: {text}");
            assert!(!text.contains("missing required argument"), "{name}: {text}");
            assert!(!http.calls().is_empty(), "{name} made no request");
        } else {
            assert!(
                !support::is_error(&result),
                "{name} rejected its own advertised arguments: {text}"
            );
            assert_eq!(http.calls().len(), 1, "{name} made no request");
        }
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
            let http = Arc::new(RecordingHttp::ok(json!({})));
            let dispatcher = support::dispatcher(Arc::clone(&http));
            let result = call(&dispatcher, name, &args);
            let text = support::text_of(&result);
            let missing = text.contains("missing required argument");
            assert_eq!(
                missing,
                required.contains(key),
                "{name}: dropping {key} (schema type {}) gave {text}",
                schema["type"]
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
