//! stdio transport end-to-end scenarios over an injected reader/writer pair.

use std::sync::Arc;

use penpotter_core::ToolDispatcher;
use penpotter_mcp_server::registration;
use penpotter_mcp_server::stdio::{handle_line, run_over};
use penpotter_mcp_server::stub::StubDispatcher;
use serde_json::Value;

fn dispatcher() -> Arc<dyn ToolDispatcher> {
    Arc::new(StubDispatcher::new("stdio"))
}

fn tools() -> Value {
    registration::embedded().tools_list_value()
}

#[test]
fn answers_initialize_and_tools_call_in_request_order() {
    let mut input = String::new();
    input.push_str(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    input.push('\n');
    input.push_str(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    input.push('\n');
    input.push_str(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"penpotter_info","arguments":{}}}"#);
    input.push('\n');

    let mut reader = std::io::Cursor::new(input.into_bytes());
    let mut output: Vec<u8> = Vec::new();
    run_over(&mut reader, &mut output, &dispatcher(), &tools());

    let text = String::from_utf8(output).expect("frames are utf-8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "notification must stay silent: {text}");
    let first: Value = serde_json::from_str(lines[0]).unwrap();
    let second: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(first["id"], 1);
    assert_eq!(second["id"], 2);
    assert_eq!(second["result"]["content"][0]["type"], "text");
}

#[test]
fn undecodable_line_yields_a_minus_32700_frame() {
    let resp = handle_line(&tools(), &dispatcher(), "{broken json").expect("answers");
    assert_eq!(resp["error"]["code"], -32700);
    assert!(resp["id"].is_null());
}

#[test]
fn blank_lines_stay_silent() {
    assert!(handle_line(&tools(), &dispatcher(), "   ").is_none());
}

#[test]
fn unknown_method_still_reports_minus_32601() {
    let resp = handle_line(
        &tools(),
        &dispatcher(),
        r#"{"jsonrpc":"2.0","id":3,"method":"nope"}"#,
    )
    .expect("answers");
    assert_eq!(resp["error"]["code"], -32601);
}
