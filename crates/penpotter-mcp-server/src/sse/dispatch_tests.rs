//! Unit tests for the dispatcher port (T007).

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use serde_json::json;

#[derive(Default)]
struct FakeDispatch {
    calls: AtomicUsize,
    tokens: Mutex<Vec<Value>>,
}

impl MessageDispatch for FakeDispatch {
    fn dispatch(&self, msg: &Value, sink: Option<ProgressSinkFactory>) -> Option<Value> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(factory) = sink {
            let token = msg
                .pointer("/params/_meta/progressToken")
                .cloned()
                .unwrap_or(Value::Null);
            self.tokens.lock().unwrap().push(token.clone());
            let _sink = factory(token);
        }
        // Notifications answer nothing (same contract as the shared wire).
        msg.get("id")?;
        Some(json!({ "jsonrpc": "2.0", "id": msg["id"].clone(), "result": {} }))
    }
}

#[test]
fn the_port_forwards_the_progress_token_to_the_factory() {
    let fake = FakeDispatch::default();
    let port: &dyn MessageDispatch = &fake;
    let msg = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "_meta": { "progressToken": "verify-1" } }
    });

    let response = port.dispatch(
        &msg,
        Some(Arc::new(|token: Value| {
            let _ = token;
            Arc::new(|_event| {})
        })),
    );

    assert!(response.is_some());
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    assert_eq!(fake.tokens.lock().unwrap().as_slice(), [json!("verify-1")]);
}

#[test]
fn a_notification_answers_none_and_installs_no_sink() {
    let fake = FakeDispatch::default();
    let port: &dyn MessageDispatch = &fake;
    let msg = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });

    assert!(port.dispatch(&msg, None).is_none());
    assert!(fake.tokens.lock().unwrap().is_empty());
}

#[test]
fn a_request_without_a_sink_still_answers() {
    let fake = FakeDispatch::default();
    let port: &dyn MessageDispatch = &fake;
    let msg = json!({ "jsonrpc": "2.0", "id": 7, "method": "ping" });

    let response = port.dispatch(&msg, None).expect("requests answer");
    assert_eq!(response["id"], 7);
    assert!(fake.tokens.lock().unwrap().is_empty());
}
