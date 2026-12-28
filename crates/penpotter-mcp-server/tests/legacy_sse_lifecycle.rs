//! Legacy HTTP+SSE transport scenarios: the endpoints are mounted on the same
//! listener as the streamable-HTTP transport and obey the bearer auth gate.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};

#[tokio::test]
async fn sse_stream_requires_auth_when_a_token_is_configured() {
    let app = common::app_with(Some("secret"), 1);
    let req = Request::builder()
        .method("GET")
        .uri("/sse")
        .body(Body::empty())
        .unwrap();
    let reply = common::send(app, req).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn messages_endpoint_requires_auth_when_a_token_is_configured() {
    let app = common::app_with(Some("secret"), 1);
    let req = Request::builder()
        .method("POST")
        .uri("/messages")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#))
        .unwrap();
    let reply = common::send(app, req).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn sse_endpoints_are_mounted_without_auth() {
    let app = common::app_with(None, 4);
    let req = Request::builder()
        .method("POST")
        .uri("/messages")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#))
        .unwrap();
    let reply = common::send(app, req).await;
    // The route exists: an unknown session id is a client error, not a 405.
    assert!(
        reply.status.is_client_error(),
        "expected a client error, got {} body: {}",
        reply.status,
        reply.body
    );
    assert_ne!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(reply.body.contains("unknown_session"), "body: {}", reply.body);
}
