//! Secret redaction scenarios: the access token never reaches a tool result, an
//! error message, a progress message or a Debug rendering.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{BodyEncoding, PenpotConfig, PenpotDispatcher, PenpotRequest, TransportError};
use penpotter_core::progress::ProgressSink;
use penpotter_core::ToolDispatcher;
use serde_json::json;

use support::RecordingHttp;

const TOKEN: &str = "s3cr3t-token-value";

fn dispatcher(http: Arc<RecordingHttp>) -> PenpotDispatcher {
    PenpotDispatcher::new(http, PenpotConfig::new("https://penpot.test", TOKEN))
}

#[test]
fn the_debug_rendering_of_a_request_redacts_the_token() {
    let request = PenpotRequest {
        url: "https://penpot.test/api/rpc/command/get-file".to_string(),
        token: TOKEN.to_string(),
        body: json!({}),
        encoding: BodyEncoding::Json,
        accept: BodyEncoding::Json,
    };

    let rendered = format!("{request:?}");

    assert!(!rendered.contains(TOKEN), "{rendered}");
    assert!(rendered.contains("redacted"), "{rendered}");
    assert!(rendered.contains("get-file"), "{rendered}");
}

#[test]
fn a_tool_result_and_its_progress_never_carry_the_token() {
    for status in [200_u16, 401, 500] {
        let http = Arc::new(RecordingHttp::status(
            status,
            json!({"type": "authentication", "code": "invalid-token"}),
        ));
        let dispatcher = dispatcher(Arc::clone(&http));
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&seen);
        let sink: ProgressSink = Arc::new(move |event| {
            recorder
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(event.message);
        });

        let result = dispatcher.call(
            "penpot_get_file",
            &json!({"fileId": "file-1"}),
            &json!({}),
            Some(sink),
        );

        let text = support::text_of(&result);
        assert!(!text.contains(TOKEN), "status {status}: {text}");
        let progress = seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .join(" | ");
        assert!(!progress.contains(TOKEN), "status {status}: {progress}");
    }
}

#[test]
fn a_transport_failure_message_never_carries_the_token() {
    let http = Arc::new(RecordingHttp::failing(TransportError::Unavailable(
        "connection refused".to_string(),
    )));
    let dispatcher = dispatcher(http);

    let result = dispatcher.call(
        "penpot_get_file",
        &json!({"fileId": "file-1"}),
        &json!({}),
        None,
    );

    let text = support::text_of(&result);
    assert!(support::is_error(&result));
    assert!(!text.contains(TOKEN), "{text}");
}

#[test]
fn a_missing_credential_message_names_the_variable_not_a_value() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let port: Arc<dyn penpotter_adapter_penpot::PenpotHttp> = http;
    let dispatcher = PenpotDispatcher::from_lookup(port, |_| None);

    let result = dispatcher.call(
        "penpot_get_file",
        &json!({"fileId": "file-1"}),
        &json!({}),
        None,
    );

    let text = support::text_of(&result);
    assert!(text.contains("PENPOTTER_PENPOT_TOKEN"), "{text}");
}
