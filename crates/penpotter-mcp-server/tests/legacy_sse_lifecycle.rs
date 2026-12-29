//! Legacy HTTP+SSE transport scenarios: bearer auth gate, stream opening,
//! session capacity and the message round trip on the session stream.

mod common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn open_stream(app: Router) -> (StatusCode, Option<String>, Body) {
    let req = Request::builder()
        .method("GET")
        .uri("/sse")
        .header("accept", "text/event-stream")
        .header("host", "127.0.0.1:3003")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.expect("router answers");
    let status = resp.status();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (status, content_type, resp.into_body())
}

/// Reads the next frame of a streaming body with a deadline.
async fn next_frame(body: &mut Body) -> String {
    let frame = tokio::time::timeout(Duration::from_secs(5), body.frame())
        .await
        .expect("a frame within the deadline")
        .expect("the stream is still open")
        .expect("the frame decodes");
    let data = frame.into_data().expect("a data frame");
    String::from_utf8_lossy(&data).to_string()
}

/// Skips keep-alive comment frames until the next `message` event arrives.
async fn next_message_frame(body: &mut Body) -> String {
    for _ in 0..40 {
        let text = next_frame(body).await;
        if text.contains("event: message") {
            return text;
        }
    }
    panic!("no message frame arrived within 40 frames");
}

fn session_id_from_endpoint(frame: &str) -> String {
    let marker = "sessionId=";
    let start = frame
        .find(marker)
        .expect("the endpoint frame carries a session id")
        + marker.len();
    frame[start..]
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect()
}

fn data_payload(frame: &str) -> &str {
    frame
        .lines()
        .find_map(|line| line.strip_prefix("data:"))
        .map(str::trim)
        .expect("the frame carries a data line")
}

#[tokio::test]
async fn sse_stream_requires_auth_when_a_token_is_configured() {
    let app = common::app_with(Some("test-credential"), 1);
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
    let app = common::app_with(Some("test-credential"), 1);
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

#[tokio::test]
async fn get_sse_opens_a_stream_and_announces_the_message_endpoint() {
    let app = common::app_with(None, 4);
    let (status, content_type, mut body) = open_stream(app).await;

    assert_eq!(status, StatusCode::OK);
    let content_type = content_type.unwrap_or_default();
    assert!(
        content_type.starts_with("text/event-stream"),
        "content-type: {content_type}"
    );
    let frame = next_frame(&mut body).await;
    assert!(frame.contains("event: endpoint"), "{frame}");
    assert!(frame.contains("/messages?sessionId="), "{frame}");
    let id = session_id_from_endpoint(&frame);
    assert_eq!(id.len(), 32, "session id must be 32 hex chars: {frame}");
}

#[tokio::test]
async fn session_capacity_rejects_the_extra_stream() {
    let app = common::app_with(None, 1);
    let (status, _ct, _first) = open_stream(app.clone()).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _ct, mut second) = open_stream(app).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let frame = next_frame(&mut second).await;
    assert!(
        frame.contains("session_capacity_reached"),
        "body: {frame}"
    );
}

#[tokio::test]
async fn initialize_round_trip_delivers_the_response_on_the_stream() {
    let app = common::app_with(None, 4);
    let (status, _ct, mut body) = open_stream(app.clone()).await;
    assert_eq!(status, StatusCode::OK);
    let id = session_id_from_endpoint(&next_frame(&mut body).await);

    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
    let post = Request::builder()
        .method("POST")
        .uri(format!("/messages?sessionId={id}"))
        .header("content-type", "application/json")
        .header("host", "127.0.0.1:3003")
        .body(Body::from(init))
        .unwrap();
    let reply = app.oneshot(post).await.expect("router answers");
    assert_eq!(reply.status(), StatusCode::ACCEPTED);

    let frame = next_message_frame(&mut body).await;
    let payload: Value = serde_json::from_str(data_payload(&frame)).expect("payload json");
    assert_eq!(payload["id"], json!(1));
    assert_eq!(payload["result"]["serverInfo"]["name"], json!("penpotter"));

    // A request before `initialize` is refused with -32002 on a fresh session.
    let app = common::app_with(None, 4);
    let (status, _ct, mut body) = open_stream(app.clone()).await;
    assert_eq!(status, StatusCode::OK);
    let id = session_id_from_endpoint(&next_frame(&mut body).await);
    let ping = r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#;
    let post = Request::builder()
        .method("POST")
        .uri(format!("/messages?sessionId={id}"))
        .header("content-type", "application/json")
        .header("host", "127.0.0.1:3003")
        .body(Body::from(ping))
        .unwrap();
    let reply = app.oneshot(post).await.expect("router answers");
    assert_eq!(reply.status(), StatusCode::ACCEPTED);

    let frame = next_message_frame(&mut body).await;
    let payload: Value = serde_json::from_str(data_payload(&frame)).expect("payload json");
    assert_eq!(payload["error"]["code"], json!(-32002));
}
