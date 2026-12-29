//! Host/Origin guard scenarios: the allowlist rules of `HostGuard` and the
//! 403 answers the HTTP router gives for a foreign Host or Origin.

mod common;

use axum::http::{Request, StatusCode};
use penpotter_mcp_server::http::guard::{HostGuard, ALLOWED_HOSTS_ENV};
use serde_json::Value;

const JSON_HEADERS: &[(&str, &str)] = &[
    ("content-type", "application/json"),
    ("accept", "application/json, text/event-stream"),
];

fn body_of(reply: &common::Reply) -> Value {
    serde_json::from_str(&reply.body).expect("json body")
}

#[test]
fn local_host_headers_pass_the_default_guard() {
    let guard = HostGuard::default_guard();
    for host in [
        "localhost",
        "localhost:3004",
        "127.0.0.1",
        "127.0.0.1:3004",
        "[::1]",
        "[::1]:3004",
    ] {
        assert!(
            guard.check(Some(host), None).is_ok(),
            "host {host} must pass the default allowlist"
        );
    }
}

#[test]
fn a_foreign_host_is_rejected() {
    let guard = HostGuard::allowing(&["localhost", "127.0.0.1"]);
    let error = guard.check(Some("evil.example"), None).expect_err("foreign host");
    assert!(error.contains("evil.example"), "{error}");
}

#[test]
fn a_request_without_origin_passes_but_a_foreign_origin_does_not() {
    let guard = HostGuard::default_guard();
    assert!(guard.check(Some("127.0.0.1:3004"), None).is_ok());
    assert!(guard
        .check(Some("127.0.0.1:3004"), Some("http://127.0.0.1:9999"))
        .is_ok());
    assert!(guard
        .check(Some("127.0.0.1:3004"), Some("http://evil.example"))
        .is_err());
    assert!(guard.check(Some("127.0.0.1:3004"), Some("null")).is_err());
}

#[test]
fn a_missing_host_header_is_rejected() {
    let guard = HostGuard::default_guard();
    let error = guard.check(None, None).expect_err("missing host");
    assert!(error.contains("Host"), "{error}");
}

#[test]
fn the_allowlist_can_be_configured_and_a_star_allows_any_host() {
    let configured = HostGuard::from_lookup(|key| {
        (key == ALLOWED_HOSTS_ENV).then(|| "Example.ORG, 10.0.0.5".to_string())
    })
    .expect("valid allowlist");
    assert!(configured.check(Some("example.org:443"), None).is_ok());
    assert!(configured.check(Some("10.0.0.5"), None).is_ok());
    assert!(configured.check(Some("localhost"), None).is_err());

    let any = HostGuard::from_lookup(|key| (key == ALLOWED_HOSTS_ENV).then(|| "*".to_string()))
        .expect("star");
    assert!(any.check(Some("anything.example"), Some("https://elsewhere.example")).is_ok());
}

#[test]
fn an_invalid_allowlist_entry_is_refused() {
    for raw in [
        "https://example.org",
        "example.org:3004",
        "[::1]:4401",
        "localhost/",
        "exa mple.org",
    ] {
        let error = HostGuard::from_lookup(|key| (key == ALLOWED_HOSTS_ENV).then(|| raw.to_string()))
            .expect_err("invalid entry");
        assert!(error.contains(ALLOWED_HOSTS_ENV), "{error}");
    }
}

#[tokio::test]
async fn the_router_answers_403_for_a_foreign_host() {
    let app = common::app_with(None, 4);
    let mut req = common::post_mcp(
        JSON_HEADERS,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    );
    req.headers_mut()
        .insert("host", "evil.example".parse().expect("header value"));

    let reply = common::send(app, req).await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let value = body_of(&reply);
    assert_eq!(value["error"]["code"], -32000);
    let message = value["error"]["message"].as_str().expect("message");
    assert!(message.contains(ALLOWED_HOSTS_ENV), "{message}");
}

#[tokio::test]
async fn the_router_answers_403_for_a_foreign_origin() {
    let app = common::app_with(None, 4);
    let mut req = common::post_mcp(
        JSON_HEADERS,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    );
    req.headers_mut()
        .insert("host", "127.0.0.1:3004".parse().expect("header value"));
    req.headers_mut()
        .insert("origin", "http://evil.example".parse().expect("header value"));

    let reply = common::send(app, req).await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let value = body_of(&reply);
    assert_eq!(value["error"]["code"], -32000);
    let message = value["error"]["message"].as_str().expect("message");
    assert!(message.contains(ALLOWED_HOSTS_ENV), "{message}");
}

#[tokio::test]
async fn the_legacy_sse_route_is_guarded_too() {
    let mut req = Request::builder()
        .method("GET")
        .uri("/sse")
        .header("accept", "text/event-stream")
        .header("host", "evil.example")
        .body(axum::body::Body::empty())
        .expect("request");
    let app = common::app_with(None, 4);

    let reply = common::send(app, std::mem::take(&mut req)).await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}
