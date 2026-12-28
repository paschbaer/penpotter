//! Streamable-HTTP transport scenarios: gates, auth, error frames and the SSE
//! upgrade decision.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::Value;

const JSON_HEADERS: &[(&str, &str)] = &[
    ("content-type", "application/json"),
    ("accept", "application/json, text/event-stream"),
];

#[tokio::test]
async fn tools_list_over_post_mcp_returns_the_catalog() {
    let app = common::app_with(None, 4);
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let reply = common::send(app, common::post_mcp(JSON_HEADERS, body)).await;
    assert_eq!(reply.status, StatusCode::OK);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["result"]["tools"][0]["name"], "penpotter_info");
}

#[tokio::test]
async fn health_reports_the_service_identity() {
    let app = common::app_with(None, 4);
    let req = Request::builder().method("GET").uri("/health").body(Body::empty()).unwrap();
    let reply = common::send(app, req).await;
    assert_eq!(reply.status, StatusCode::OK);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["name"], "penpotter");
    assert_eq!(value["status"], "ok");
}

#[tokio::test]
async fn a_message_without_a_method_echoes_the_known_id() {
    let app = common::app_with(None, 4);
    let body = r#"{"jsonrpc":"2.0","id":6}"#;
    let reply = common::send(app, common::post_mcp(JSON_HEADERS, body)).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["error"]["code"], -32600);
    assert_eq!(value["id"], 6);
}

#[tokio::test]
async fn get_mcp_is_method_not_allowed() {
    let app = common::app_with(None, 4);
    let req = Request::builder().method("GET").uri("/mcp").body(Body::empty()).unwrap();
    let reply = common::send(app, req).await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["error"]["code"], -32000);
}

#[tokio::test]
async fn batch_body_is_rejected_with_minus_32600() {
    let app = common::app_with(None, 4);
    let body = r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#;
    let reply = common::send(app, common::post_mcp(JSON_HEADERS, body)).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["error"]["code"], -32600);
}

#[tokio::test]
async fn notification_post_is_accepted_with_an_empty_body() {
    let app = common::app_with(None, 4);
    let body = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let reply = common::send(app, common::post_mcp(JSON_HEADERS, body)).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);
    assert!(reply.body.is_empty(), "empty body: {}", reply.body);
}

#[tokio::test]
async fn undecodable_body_is_rejected_with_minus_32700() {
    let app = common::app_with(None, 4);
    let reply = common::send(app, common::post_mcp(JSON_HEADERS, "{not json")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["error"]["code"], -32700);
}

#[tokio::test]
async fn bearer_auth_is_enforced_when_a_token_is_configured() {
    let app = common::app_with(Some("secret"), 4);
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let denied = common::send(app.clone(), common::post_mcp(JSON_HEADERS, body)).await;
    assert_eq!(denied.status, StatusCode::UNAUTHORIZED);

    let mut headers = JSON_HEADERS.to_vec();
    headers.push(("authorization", "Bearer secret"));
    let allowed = common::send(app, common::post_mcp(&headers, body)).await;
    assert_eq!(allowed.status, StatusCode::OK);
}

#[tokio::test]
async fn accept_event_stream_with_a_progress_token_upgrades_to_sse() {
    let app = common::app_with(None, 4);
    let headers = [
        ("content-type", "application/json"),
        ("accept", "application/json, text/event-stream"),
    ];
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"penpotter_info","arguments":{},"_meta":{"progressToken":"p-1"}}}"#;
    let reply = common::send(app, common::post_mcp(&headers, body)).await;
    assert_eq!(reply.status, StatusCode::OK);
    let content_type = reply.content_type.unwrap_or_default();
    assert!(content_type.starts_with("text/event-stream"), "{content_type}");
}

#[tokio::test]
async fn accept_without_event_stream_is_rejected_with_406() {
    let app = common::app_with(None, 4);
    let headers = [("content-type", "application/json"), ("accept", "application/json")];
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let reply = common::send(app, common::post_mcp(&headers, body)).await;
    assert_eq!(reply.status, StatusCode::NOT_ACCEPTABLE);
}

#[tokio::test]
async fn non_json_content_type_is_rejected_with_415() {
    let app = common::app_with(None, 4);
    let headers = [
        ("content-type", "text/plain"),
        ("accept", "application/json, text/event-stream"),
    ];
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let reply = common::send(app, common::post_mcp(&headers, body)).await;
    assert_eq!(reply.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn delete_mcp_is_method_not_allowed() {
    let app = common::app_with(None, 4);
    let req = Request::builder()
        .method("DELETE")
        .uri("/mcp")
        .body(Body::empty())
        .unwrap();
    let reply = common::send(app, req).await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    let value: Value = serde_json::from_str(&reply.body).expect("json body");
    assert_eq!(value["error"]["code"], -32000);
}

#[tokio::test]
async fn an_inbound_session_id_is_echoed_but_never_minted() {
    let app = common::app_with(None, 4);
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

    let mut headers = JSON_HEADERS.to_vec();
    headers.push(("mcp-session-id", "client-supplied-1"));
    let echoed = common::send(app.clone(), common::post_mcp(&headers, body)).await;
    assert_eq!(echoed.status, StatusCode::OK);
    assert_eq!(echoed.session_id.as_deref(), Some("client-supplied-1"));

    let minted = common::send(app, common::post_mcp(JSON_HEADERS, body)).await;
    assert_eq!(minted.status, StatusCode::OK);
    assert_eq!(minted.session_id, None, "stateless mode never mints a session id");
}
