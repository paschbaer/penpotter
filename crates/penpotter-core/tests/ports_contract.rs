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
    assert!(registry.offers("a_tool"));
    assert!(registry.schema_for("a_tool").is_some());
}
