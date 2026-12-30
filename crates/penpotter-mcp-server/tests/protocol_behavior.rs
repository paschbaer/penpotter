//! Protocol behavior scenarios (Protocol Surface context): the shared wire
//! dispatch over a dispatcher port and the frozen tool catalog.

use std::collections::HashSet;
use std::sync::Arc;

use penpotter_core::ToolDispatcher;
use penpotter_mcp_server::registration;
use penpotter_mcp_server::stub::StubDispatcher;
use penpotter_mcp_server::wire::{handle_request, handle_request_with_progress, is_notification};
use serde_json::{json, Value};

fn dispatcher() -> Arc<dyn ToolDispatcher> {
    Arc::new(StubDispatcher::new("stdio"))
}

fn tools() -> Value {
    registration::embedded().tools_list_value()
}

/// The frozen catalog as the repository publishes it (independent of the
/// embedded copy).
fn fixture_catalog() -> Value {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-fixtures/tool-catalog.json"
    ))
    .expect("fixture readable");
    serde_json::from_str(&raw).expect("fixture json")
}

#[test]
fn initialize_echoes_the_protocol_version_and_announces_penpotter() {
    let req = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18" }
    });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("initialize answers");
    assert_eq!(resp["result"]["protocolVersion"], json!("2025-06-18"));
    assert_eq!(resp["result"]["capabilities"]["tools"], json!({}));
    assert_eq!(resp["result"]["serverInfo"]["name"], json!("penpotter"));
    assert_eq!(resp["result"]["serverInfo"]["version"], json!("0.1.0"));
}

#[test]
fn initialize_announces_the_tool_surface_in_instructions() {
    let req = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18" }
    });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("initialize answers");
    let instructions = resp["result"]["instructions"]
        .as_str()
        .expect("initialize carries MCP instructions");
    assert!(
        instructions.contains("penpot_get_shape"),
        "names the shape reader: {instructions}"
    );
    assert!(
        instructions.contains("penpot_list_library"),
        "names the library reader: {instructions}"
    );
    assert!(
        instructions.contains("include"),
        "mentions the include selector: {instructions}"
    );
}

#[test]
fn ping_returns_an_empty_result() {
    let req = json!({ "jsonrpc": "2.0", "id": 7, "method": "ping" });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("ping answers");
    assert_eq!(resp["id"], json!(7));
    assert_eq!(resp["result"], json!({}));
}

#[test]
fn tools_list_response_equals_the_frozen_fixture() {
    let fixture = fixture_catalog();
    let req = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("tools/list answers");

    // The response carries exactly the published catalog, in order.
    assert_eq!(resp["result"]["tools"], fixture);
    // The embedded copy and the repository fixture cannot drift apart.
    assert_eq!(
        registration::embedded().surface_canonical_json(),
        penpotter_core::tool::canonicalize(&fixture)
    );
}

#[test]
fn every_catalog_entry_declares_a_unique_name_description_and_object_schema() {
    let fixture = fixture_catalog();
    let list = fixture.as_array().expect("catalog is an array");
    assert!(!list.is_empty(), "the catalog must not be empty");
    let mut names = HashSet::new();
    for entry in list {
        let name = entry["name"].as_str().expect("name is a string");
        assert!(!name.is_empty(), "a tool name must not be empty");
        assert!(names.insert(name.to_string()), "duplicate tool name {name}");
        assert!(
            entry["description"]
                .as_str()
                .map(|d| !d.is_empty())
                .unwrap_or(false),
            "tool {name} must declare a non-empty description"
        );
        assert_eq!(
            entry["inputSchema"]["type"],
            json!("object"),
            "tool {name} must declare an object input schema"
        );
    }
}

#[test]
fn tools_list_advertises_the_penpotter_info_tool() {
    let req = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("tools/list answers");
    let list = resp["result"]["tools"].as_array().expect("tools array");
    assert!(
        list.iter().any(|t| t["name"] == json!("penpotter_info")),
        "penpotter_info must be advertised"
    );
}

#[test]
fn tools_call_for_the_stub_tool_returns_the_identity() {
    let req = json!({
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": { "name": "penpotter_info", "arguments": {} }
    });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("tools/call answers");
    let text = resp["result"]["content"][0]["text"].as_str().unwrap();
    let identity: Value = serde_json::from_str(text).expect("identity is json");
    assert_eq!(identity["name"], json!("penpotter"));
    assert!(resp["result"].get("isError").is_none(), "not an error");
}

#[test]
fn unknown_tool_is_a_tool_result_error_not_a_jsonrpc_error() {
    let req = json!({
        "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": { "name": "no_such_tool", "arguments": {} }
    });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("answers");
    assert_eq!(resp["result"]["isError"], json!(true));
    assert!(resp.get("error").is_none(), "no JSON-RPC error frame");
    let text = resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("no_such_tool"), "names the tool: {text}");
}

#[test]
fn notification_frames_are_never_answered() {
    let req = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert!(is_notification(&req));
    assert!(handle_request(&tools(), &dispatcher(), &req).is_none());
}

#[test]
fn unknown_method_yields_minus_32601() {
    let req = json!({ "jsonrpc": "2.0", "id": 5, "method": "nope" });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("answers");
    assert_eq!(resp["error"]["code"], json!(-32601));
    assert_eq!(resp["error"]["message"], json!("Method not found: nope"));
}

#[test]
fn undecodable_json_yields_minus_32700_with_null_id() {
    let frame = penpotter_mcp_server::wire::parse_error_frame();
    assert_eq!(frame["error"]["code"], json!(-32700));
    assert!(frame["id"].is_null());
}

#[test]
fn progress_token_binds_a_sink_only_when_present() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let factory = {
        let seen = Arc::clone(&seen);
        Arc::new(move |token: Value| {
            seen.lock().unwrap().push(token);
            Arc::new(|_event| {}) as penpotter_core::ProgressSink
        })
    };
    let req = json!({
        "jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": { "name": "penpotter_info", "arguments": {},
                    "_meta": { "progressToken": "p-1" } }
    });
    let _ = handle_request_with_progress(&tools(), &dispatcher(), &req, Some(factory));
    assert_eq!(seen.lock().unwrap().as_slice(), [json!("p-1")]);

    let seen2 = Arc::new(std::sync::Mutex::new(Vec::new()));
    let factory2 = {
        let seen2 = Arc::clone(&seen2);
        Arc::new(move |token: Value| {
            seen2.lock().unwrap().push(token);
            Arc::new(|_event| {}) as penpotter_core::ProgressSink
        })
    };
    let plain = json!({
        "jsonrpc": "2.0", "id": 10, "method": "tools/call",
        "params": { "name": "penpotter_info", "arguments": {} }
    });
    let _ = handle_request_with_progress(&tools(), &dispatcher(), &plain, Some(factory2));
    assert!(seen2.lock().unwrap().is_empty());
}

#[test]
fn a_non_object_body_is_an_invalid_request_not_a_method_not_found() {
    let resp = handle_request(&tools(), &dispatcher(), &json!([1, 2, 3])).expect("answers");
    assert_eq!(resp["error"]["code"], json!(-32600));
    assert!(resp["id"].is_null());
}

#[test]
fn a_message_without_a_method_is_an_invalid_request() {
    let req = json!({ "jsonrpc": "2.0", "id": 6 });
    let resp = handle_request(&tools(), &dispatcher(), &req).expect("answers");
    assert_eq!(resp["error"]["code"], json!(-32600));
    assert_eq!(resp["id"], json!(6));
    assert_eq!(resp["error"]["message"], json!("Invalid Request"));
}
