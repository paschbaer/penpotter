//! Response mapping scenarios: a Penpot answer or a transport failure becomes
//! a success tool result or a typed contract error.

mod support;

use std::sync::Arc;

use penpotter_adapter_penpot::response::{error_for_status, from_transport_error};
use penpotter_adapter_penpot::TransportError;
use penpotter_core::ErrorCode;
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

fn call(dispatcher: &penpotter_adapter_penpot::PenpotDispatcher, name: &str, args: Value) -> Value {
    dispatcher.call(name, &args, &json!({}), None)
}

#[test]
fn a_successful_response_is_returned_as_json_text() {
    let body = json!({"id": "file-1", "name": "Landing page"});
    let http = Arc::new(RecordingHttp::ok(body.clone()));
    let dispatcher = support::dispatcher(http);

    let result = call(&dispatcher, "penpot_get_file", json!({"fileId": "file-1"}));

    assert!(!support::is_error(&result), "result: {result}");
    let parsed: Value = serde_json::from_str(&support::text_of(&result)).expect("json text");
    assert_eq!(parsed, body);
}

#[test]
fn unauthorized_statuses_map_to_upstream_unauthorized() {
    for status in [401_u16, 403] {
        let http = Arc::new(RecordingHttp::status(status, json!({"type": "auth"})));
        let dispatcher = support::dispatcher(http);

        let result = call(&dispatcher, "penpot_get_file", json!({"fileId": "file-1"}));

        assert!(support::is_error(&result), "status {status}");
        assert!(
            support::text_of(&result).contains("upstream.unauthorized"),
            "status {status}: {}",
            support::text_of(&result)
        );
    }
}

#[test]
fn a_penpot_error_body_is_projected_into_the_message() {
    let body = json!({
        "type": "not-found",
        "code": "object-not-found",
        "hint": "file file-1 does not exist"
    });
    let http = Arc::new(RecordingHttp::status(404, body));
    let dispatcher = support::dispatcher(http);

    let result = call(&dispatcher, "penpot_get_file", json!({"fileId": "file-1"}));

    let text = support::text_of(&result);
    assert!(support::is_error(&result));
    assert!(text.contains("upstream.error"), "{text}");
    assert!(text.contains("not-found"), "{text}");
    assert!(text.contains("object-not-found"), "{text}");
    assert!(text.contains("does not exist"), "{text}");
}

#[test]
fn a_validation_error_carries_a_bounded_explain_excerpt() {
    let explain = format!("Errors:\n[{{:path [:changes 0 :mov-objects :parent-id]}}] {}", "x".repeat(1000));
    let body = json!({
        "type": "validation",
        "code": "params-validation",
        "hint": "invalid params for update-file (parent-id)",
        "explain": explain
    });

    let error = error_for_status(400, &body);

    assert!(
        error
            .message
            .contains("penpot validation: params-validation (invalid params for update-file (parent-id))"),
        "{}",
        error.message
    );
    assert!(error.message.contains(":mov-objects"), "{}", error.message);
    let marker = error.message.find("Errors:").expect("explain excerpt is present");
    let rest: Vec<char> = error.message[marker..].chars().collect();
    assert!(rest.len() <= 400, "the explain excerpt is bounded, got {}", rest.len());
    assert!(rest.contains(&'x'), "the excerpt keeps the explain text");
}

#[test]
fn a_validation_error_without_explain_keeps_its_message() {
    let body = json!({"type": "validation", "code": "params-validation", "hint": "h"});
    let error = error_for_status(400, &body);
    assert_eq!(error.message, "penpot validation: params-validation (h)");
}

#[test]
fn a_large_error_body_is_truncated() {
    let body = json!({"detail": "x".repeat(2000)});
    let http = Arc::new(RecordingHttp::status(500, body));
    let dispatcher = support::dispatcher(http);

    let text = support::text_of(&call(
        &dispatcher,
        "penpot_get_file",
        json!({"fileId": "file-1"}),
    ));

    assert!(
        text.len() < 500,
        "message not truncated: {} chars",
        text.len()
    );
    assert!(text.contains("(POST https://penpot.test/api/rpc/command/get-file)"), "{text}");
}

#[test]
fn an_upstream_error_names_the_requested_url_without_the_token() {
    let http = Arc::new(RecordingHttp::status(404, Value::Null));
    let dispatcher = support::dispatcher(http);

    let text = support::text_of(&call(
        &dispatcher,
        "penpot_get_file",
        json!({"fileId": "file-1"}),
    ));

    assert!(text.contains("HTTP 404"), "{text}");
    assert!(text.contains("(POST https://penpot.test/api/rpc/command/get-file)"), "{text}");
    assert!(!text.contains("tok-123"), "{text}");
}

#[test]
fn server_errors_and_rate_limits_are_retryable() {
    assert!(error_for_status(500, &json!({})).retryable);
    assert!(error_for_status(503, &json!({})).retryable);
    assert!(error_for_status(429, &json!({})).retryable);
}

#[test]
fn client_errors_and_unauthorized_are_not_retryable() {
    assert!(!error_for_status(400, &json!({})).retryable);
    assert!(!error_for_status(404, &json!({})).retryable);
    let unauthorized = error_for_status(401, &json!({}));
    assert!(!unauthorized.retryable);
    assert_eq!(unauthorized.code, ErrorCode::UpstreamUnauthorized);
}

#[test]
fn an_unavailable_transport_maps_to_transport_unavailable() {
    let http = Arc::new(RecordingHttp::failing(TransportError::Unavailable(
        "no client wired".to_string(),
    )));
    let dispatcher = support::dispatcher(http);

    let result = call(&dispatcher, "penpot_get_file", json!({"fileId": "file-1"}));

    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("upstream.transport_unavailable"), "{text}");
    assert!(text.contains("no client wired"), "{text}");
}

#[test]
fn a_transport_timeout_is_retryable_and_a_protocol_error_is_not() {
    let timeout = from_transport_error(TransportError::Timeout("slow".to_string()));
    assert_eq!(timeout.code, ErrorCode::UpstreamFailed);
    assert!(timeout.retryable);

    let protocol = from_transport_error(TransportError::Protocol("bad json".to_string()));
    assert_eq!(protocol.code, ErrorCode::UpstreamFailed);
    assert!(!protocol.retryable);
}

#[test]
fn an_oversized_response_maps_to_a_non_retryable_upstream_error() {
    let error = from_transport_error(TransportError::TooLarge("too big".to_string()));
    assert_eq!(error.code, ErrorCode::UpstreamFailed);
    assert!(!error.retryable, "an oversized body is not retryable");
    assert!(error.message.contains("too big"), "{}", error.message);
}
