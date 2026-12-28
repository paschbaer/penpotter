//! Hand-rolled MCP JSON-RPC wire: the ONE protocol dispatch shared by the
//! stdio and streamable-HTTP transports, delegating every tool call to the
//! [`penpotter_core::ToolDispatcher`] port. Foreign notifications (method
//! present, no `id`) are NEVER answered.

use std::sync::Arc;

use penpotter_core::progress::ProgressSinkFactory;
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use crate::startup::{SERVER_NAME, SERVER_VERSION};

/// True for notification frames: a `method` with NO `id` key. These are
/// one-way messages — answering them would corrupt the wire protocol.
pub fn is_notification(req: &Value) -> bool {
    req.get("method").is_some() && req.get("id").is_none()
}

/// JSON-RPC -32700 parse-error frame (id null) for undecodable input.
pub fn parse_error_frame() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": { "code": -32700, "message": "Parse error" },
    })
}

/// True when the frozen catalog offers `name` (tools/list surface).
fn catalog_offers(tools: &Value, name: &str) -> bool {
    tools
        .as_array()
        .map(|list| {
            list.iter()
                .any(|t| t.get("name").and_then(|n| n.as_str()) == Some(name))
        })
        .unwrap_or(false)
}

/// Dispatch ONE decoded JSON-RPC message. Returns `None` for notifications
/// (silence), otherwise the response frame.
pub fn handle_request(
    tools: &Value,
    dispatcher: &Arc<dyn ToolDispatcher>,
    req: &Value,
) -> Option<Value> {
    handle_request_with_progress(tools, dispatcher, req, None)
}

/// [`handle_request`] with the transport's progress-sink factory: the
/// request's `params._meta.progressToken` (default `null`) is bound into the
/// sink; without a factory the behaviour is unchanged.
pub fn handle_request_with_progress(
    tools: &Value,
    dispatcher: &Arc<dyn ToolDispatcher>,
    req: &Value,
    sink_factory: Option<ProgressSinkFactory>,
) -> Option<Value> {
    if is_notification(req) {
        return None;
    }
    let method = req["method"].as_str().unwrap_or("");
    let id = req["id"].clone();
    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": req["params"]["protocolVersion"].clone(),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
            },
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": tools },
        }),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("").to_string();
            if !catalog_offers(tools, &name) {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{
                            "text": format!(
                                "internal_error: tool {name} is outside the transcript shim surface"
                            ),
                            "type": "text",
                        }],
                        "isError": true,
                    },
                })
            } else {
                let args = req["params"]["arguments"].clone();
                let meta = req["params"]["_meta"].clone();
                let sink = match (progress_token(req), sink_factory) {
                    (Some(token), Some(factory)) => Some(factory(token)),
                    _ => None,
                };
                let result = dispatcher.call(&name, &args, &meta, sink);
                json!({ "jsonrpc": "2.0", "id": id, "result": result })
            }
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {other}") },
        }),
    };
    Some(response)
}

/// The request's progress token, if it carries one (MCP: string|number).
///
/// A present-but-null `progressToken` is treated as absent, mirroring the HTTP
/// upgrade check — otherwise one layer would stream and the other would not.
fn progress_token(req: &Value) -> Option<Value> {
    let token = req.pointer("/params/_meta/progressToken")?;
    match token {
        Value::String(_) | Value::Number(_) => Some(token.clone()),
        _ => None,
    }
}
