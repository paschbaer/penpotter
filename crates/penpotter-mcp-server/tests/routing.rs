//! Routing scenarios: the composed dispatcher sends the identity tool to the
//! stub and every other tool to the backend dispatcher.

use std::sync::Arc;

use penpotter_core::progress::ProgressSink;
use penpotter_core::ToolDispatcher;
use penpotter_mcp_server::registration;
use penpotter_mcp_server::routing::RoutingDispatcher;
use penpotter_mcp_server::stub::StubDispatcher;
use penpotter_mcp_server::wire::handle_request;
use serde_json::{json, Value};

/// Backend stub that answers every call with its own marker text.
struct Marker(&'static str);

impl ToolDispatcher for Marker {
    fn call(&self, _name: &str, _args: &Value, _meta: &Value, _sink: Option<ProgressSink>) -> Value {
        json!({"content": [{"type": "text", "text": self.0}]})
    }
}

fn composed() -> Arc<dyn ToolDispatcher> {
    Arc::new(RoutingDispatcher::new(
        Arc::new(StubDispatcher::new("stdio")),
        vec!["penpotter_info"],
        Arc::new(Marker("backend")),
    ))
}

fn call_tool(name: &str) -> Value {
    let tools = registration::embedded().tools_list_value();
    let req = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": name, "arguments": {} }
    });
    handle_request(&tools, &composed(), &req).expect("tools/call answers")
}

#[test]
fn the_identity_tool_is_answered_by_the_primary_dispatcher() {
    let response = call_tool("penpotter_info");
    let text = response["result"]["content"][0]["text"].as_str().unwrap();
    let identity: Value = serde_json::from_str(text).expect("identity is json");
    assert_eq!(identity["name"], json!("penpotter"));
}

#[test]
fn a_penpot_tool_is_forwarded_to_the_backend_dispatcher() {
    let response = call_tool("penpot_get_file");
    assert_eq!(response["result"]["content"][0]["text"], json!("backend"));
}

#[test]
fn a_tool_name_outside_the_identity_list_is_still_forwarded_to_the_backend() {
    let response = call_tool("no_such_tool");
    assert_eq!(response["result"]["content"][0]["text"], json!("backend"));
}
