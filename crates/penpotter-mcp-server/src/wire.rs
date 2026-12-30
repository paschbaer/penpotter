//! Hand-rolled MCP JSON-RPC wire: the ONE protocol dispatch shared by the
//! stdio and streamable-HTTP transports, delegating every tool call to the
//! [`penpotter_core::ToolDispatcher`] port. Foreign notifications (method
//! present, no `id`) are NEVER answered.
//!
//! Request validation mirrors the HTTP transport: a non-object body or a
//! message without a string `method` is a JSON-RPC invalid request (-32600),
//! never a method-not-found (-32601).

use std::sync::Arc;

use penpotter_core::progress::ProgressSinkFactory;
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use crate::startup::{SERVER_NAME, SERVER_VERSION};

/// MCP `instructions` of the `initialize` answer: the one place that tells a
/// client what the tool surface offers beyond the first sentence of each tool
/// description. Agents summarize a tool list from those descriptions alone —
/// without this text they report the compact default and miss the opt-in
/// detail and the library reader.
pub const INSTRUCTIONS: &str = "penpotter drives Penpot through its REST/RPC API. \
Shape reads are compact by default: penpot_list_shapes answers id, type, name and page per match; \
penpot_get_shape answers identity, placement and box and adds extra detail when its include argument \
names text (text content and typography), fills (fills and strokes) or component (component-instance flags). \
The library metadata of a file — colors, typographies, components and token sets (summarised by type, set \
and item count; the token values stay in the file) — is read with penpot_list_library. \
Each write changes Penpot state — penpot_rename_shape, penpot_create_rect, penpot_set_shape_geometry, \
penpot_delete_shape, the text tools penpot_set_shape_text, penpot_create_text and penpot_set_shape_typography, \
the page tools penpot_create_page, penpot_rename_page, penpot_delete_page and penpot_duplicate_page, the shape \
type tools penpot_create_frame, penpot_create_ellipse, penpot_create_path and penpot_create_group, the image \
tool penpot_create_image, the property tools penpot_set_shape_fills, penpot_set_shape_properties and \
penpot_set_shape_rotation, penpot_duplicate_shape, penpot_move_shape, penpot_restore_snapshot, penpot_set_shape_attr, and the \
rename/delete/create/duplicate tools of teams, projects and files. The shape, text, page, property, structure, \
media and snapshot tools report verified plus the revision before and after from a read-back; the team, project and \
file RPC writes answer the RPC result directly.";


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

/// JSON-RPC -32600 invalid-request frame; `id` is echoed when it was known.
pub fn invalid_request_frame(id: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32600, "message": "Invalid Request" },
    })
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
    if !req.is_object() {
        return Some(invalid_request_frame(Value::Null));
    }
    let Some(method) = req["method"].as_str() else {
        return Some(invalid_request_frame(
            req.get("id").cloned().unwrap_or(Value::Null),
        ));
    };
    let id = req["id"].clone();
    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": req["params"]["protocolVersion"].clone(),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
                "instructions": INSTRUCTIONS,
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
            let args = req["params"]["arguments"].clone();
            let meta = req["params"]["_meta"].clone();
            let sink = match (progress_token(req), sink_factory) {
                (Some(token), Some(factory)) => Some(factory(token)),
                _ => None,
            };
            let result = dispatcher.call(&name, &args, &meta, sink);
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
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
