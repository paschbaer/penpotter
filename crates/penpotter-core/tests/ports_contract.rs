//! Port contract tests for the Server Core Ports bounded context: the error
//! projection and the catalog validation the protocol layer relies on.

use penpotter_core::{ErrorCode, PenpotterError, ToolCatalog};
use serde_json::json;

#[test]
fn error_projects_to_an_mcp_tool_result_frame() {
    // Given a PenpotterError with code ToolNotFound
    let err = PenpotterError::new(ErrorCode::ToolNotFound, "no such tool", false);
    // When projected to a tool result frame
    let frame = err.to_tool_result();
    // Then isError is true and the text carries code and message
    assert_eq!(frame["isError"], json!(true));
    let text = frame["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("contract.unsupported_function"), "{text}");
    assert!(text.contains("no such tool"), "{text}");
    assert!(
        !text.contains("retryable"),
        "a non-retryable error must not invite a retry: {text}"
    );
}

#[test]
fn a_retryable_error_is_marked_as_such_in_the_tool_result() {
    let err = PenpotterError::new(ErrorCode::UpstreamFailed, "HTTP 503", true);
    let frame = err.to_tool_result();
    let text = frame["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("upstream.error"), "{text}");
    assert!(text.ends_with("(retryable)"), "{text}");
    assert_eq!(err.to_string(), text, "Display and frame agree");
}

#[test]
fn catalog_rejects_a_duplicate_tool_name() {
    let catalog = json!([
        { "name": "penpotter_info", "description": "a", "inputSchema": { "type": "object" } },
        { "name": "penpotter_info", "description": "b", "inputSchema": { "type": "object" } }
    ]);
    let err = ToolCatalog::from_value(&catalog).expect_err("duplicate name must fail");
    assert_eq!(err.code, ErrorCode::CatalogInvalid);
    assert!(err.message.contains("duplicate tool name"), "{}", err.message);
}

#[test]
fn catalog_rejects_a_tool_without_description_or_schema() {
    let catalog = json!([{ "name": "penpotter_info", "description": "x" }]);
    let err = ToolCatalog::from_value(&catalog).expect_err("missing schema must fail");
    assert_eq!(err.code, ErrorCode::CatalogInvalid);
}

#[test]
fn catalog_projection_keeps_order_and_the_three_advertised_fields() {
    let catalog = json!([
        { "name": "b_tool", "description": "b", "inputSchema": { "type": "object" }, "extra": 1 },
        { "name": "a_tool", "description": "a", "inputSchema": { "type": "object" } }
    ]);
    let registry = ToolCatalog::from_value(&catalog).expect("catalog valid");
    assert_eq!(registry.names(), vec!["b_tool", "a_tool"]);
    let projected = registry.tools_list_value();
    assert!(projected[0].get("extra").is_none(), "unknown keys are dropped");
    assert_eq!(projected[1]["name"], json!("a_tool"));
    assert_eq!(
        registry.surface_canonical_json(),
        penpotter_core::tool::canonicalize(&catalog_without_extra())
    );
}

/// The same catalog as the projection, without the dropped `extra` key.
fn catalog_without_extra() -> serde_json::Value {
    json!([
        { "name": "b_tool", "description": "b", "inputSchema": { "type": "object" } },
        { "name": "a_tool", "description": "a", "inputSchema": { "type": "object" } }
    ])
}
