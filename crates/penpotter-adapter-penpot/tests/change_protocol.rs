//! Change-protocol scenarios: reading the file revision envelope, selecting a shape and building the
//! `update-file` request, plus the read → change → read-back spike flow over a fake transport.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use penpotter_adapter_penpot::files::{
    self, mod_obj_set, new_session_id, parse_revision, select_shape, update_file_body,
};
use penpotter_adapter_penpot::{spike, PenpotConfig, PenpotHttp, PenpotRequest, PenpotResponse, TransportError};
use penpotter_core::ErrorCode;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const SHAPE_ID: &str = "33333333-3333-4333-8333-333333333333";

fn config() -> PenpotConfig {
    PenpotConfig::new("https://penpot.test", "tok-123")
}

/// A minimal `get-file` answer with one page, a root frame and one rectangle.
fn file(revn: u64, rect_name: &str) -> Value {
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": {
            "pages": [PAGE_ID],
            "pages-index": {
                PAGE_ID: {
                    "name": "Page 1",
                    "objects": {
                        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
                        SHAPE_ID: { "id": SHAPE_ID, "type": "rect", "name": rect_name }
                    }
                }
            }
        }
    })
}

#[test]
fn the_revision_and_pages_are_read_from_the_file_answer() {
    let answer = file(12, "Rectangle 1");
    let revision = parse_revision(&answer).expect("revision parses");
    assert_eq!(revision.id, FILE_ID);
    assert_eq!(revision.revn, 12);
    assert_eq!(revision.vern, 3);

    let pages = files::pages(&answer).expect("pages listed");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].id, PAGE_ID);
    assert_eq!(pages[0].name, "Page 1");
    assert_eq!(pages[0].objects, 2);
}

#[test]
fn a_malformed_file_answer_is_a_protocol_error() {
    let error = parse_revision(&json!({ "id": FILE_ID })).expect_err("revn missing");
    assert_eq!(error.code, ErrorCode::UpstreamProtocol);
    assert!(!error.retryable);

    let error = files::pages(&json!({ "id": FILE_ID })).expect_err("pages-index missing");
    assert_eq!(error.code, ErrorCode::UpstreamProtocol);
}

#[test]
fn the_pages_root_frame_is_never_selected() {
    let answer = file(1, "Rectangle 1");
    let shape = select_shape(&answer).expect("selection works").expect("a shape");
    assert_eq!(shape.id, SHAPE_ID);
    assert_eq!(shape.page_id, PAGE_ID);
    assert_eq!(shape.kind, "rect");
    assert_eq!(shape.name, "Rectangle 1");
}

#[test]
fn an_empty_file_selects_nothing() {
    let answer = json!({
        "id": FILE_ID, "revn": 0, "vern": 0,
        "data": { "pages-index": { PAGE_ID: { "name": "Page 1", "objects": {} } } }
    });
    assert!(select_shape(&answer).expect("selection works").is_none());
}

#[test]
fn find_shape_locates_a_shape_by_id() {
    let answer = file(1, "Rectangle 1");
    let found = files::find_shape(&answer, SHAPE_ID).expect("shape found");
    assert_eq!(found.name, "Rectangle 1");
    assert!(files::find_shape(&answer, "missing").is_none());
}

#[test]
fn mod_obj_set_builds_a_single_set_operation() {
    let change = mod_obj_set(PAGE_ID, SHAPE_ID, "name", json!("Spike"));
    assert_eq!(
        change,
        json!({
            "type": "mod-obj",
            "id": SHAPE_ID,
            "page-id": PAGE_ID,
            "operations": [{ "type": "set", "attr": "name", "val": "Spike" }]
        })
    );
}

#[test]
fn update_file_body_carries_the_revision_and_the_changes() {
    let changes = vec![mod_obj_set(PAGE_ID, SHAPE_ID, "name", json!("Spike"))];
    let body = update_file_body(FILE_ID, "session-1", 12, 3, &changes);
    assert_eq!(body["id"], json!(FILE_ID));
    assert_eq!(body["session-id"], json!("session-1"));
    assert_eq!(body["revn"], json!(12));
    assert_eq!(body["vern"], json!(3));
    assert_eq!(body["changes"].as_array().map(Vec::len), Some(1));
}

#[test]
fn session_ids_are_uuid_v4_shaped_and_unique() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..50 {
        let id = new_session_id().expect("entropy available");
        assert_eq!(id.len(), 36, "{id}");
        assert_eq!(id.as_bytes()[14], b'4', "version nibble: {id}");
        assert!(
            matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b'),
            "variant nibble: {id}"
        );
        assert!(seen.insert(id), "duplicate session id");
    }
}

fn dispatcher(http: &Arc<RecordingHttp>) -> penpotter_adapter_penpot::PenpotDispatcher {
    support::dispatcher(Arc::clone(http))
}

/// A transport that answers get-file, update-file, get-file in order.
fn sequence(file_after: Value) -> (Arc<RecordingHttp>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let http = Arc::new(RecordingHttp::new(move |_request: &PenpotRequest| {
        let index = counter.fetch_add(1, Ordering::SeqCst);
        let status = 200;
        let body = match index {
            0 => file(12, "Rectangle 1"),
            1 => json!({ "revn": 13, "vern": 3 }),
            _ => file_after.clone(),
        };
        Ok(PenpotResponse { status, body })
    }));
    (http, calls)
}

#[test]
fn a_read_only_spike_run_does_not_send_any_change() {
    let (http, calls) = sequence(file(12, "Rectangle 1"));
    let report = spike::run(http.as_ref(), &config(), FILE_ID, None).expect("spike runs");

    assert_eq!(calls.load(Ordering::SeqCst), 1, "only get-file");
    assert!(report.contains("revn=12 vern=3"), "{report}");
    assert!(report.contains("name=\"Rectangle 1\""), "{report}");
    assert!(report.contains("read-only run"), "{report}");
}

#[test]
fn renaming_one_shape_is_sent_and_verified_by_reading_the_file_again() {
    let (http, calls) = sequence(file(13, "Spike Rectangle"));
    let report = spike::run(http.as_ref(), &config(), FILE_ID, Some("Spike Rectangle"))
        .expect("spike runs");

    assert_eq!(calls.load(Ordering::SeqCst), 3, "get, update, get");
    let sent = http.calls();
    assert_eq!(sent[0].url, "https://penpot.test/api/rpc/command/get-file");
    assert_eq!(sent[1].url, "https://penpot.test/api/rpc/command/update-file");
    assert_eq!(sent[1].body["id"], json!(FILE_ID));
    assert_eq!(sent[1].body["revn"], json!(12));
    assert_eq!(sent[1].body["vern"], json!(3));
    assert_eq!(
        sent[1].body["changes"][0]["operations"][0],
        json!({ "type": "set", "attr": "name", "val": "Spike Rectangle" })
    );
    assert!(report.contains("VERDICT: change applied"), "{report}");
    assert!(report.contains("revn 12 -> 13"), "{report}");
}

#[test]
fn an_unchanged_shape_is_reported_as_not_applied() {
    let (http, _) = sequence(file(13, "Rectangle 1"));
    let report = spike::run(http.as_ref(), &config(), FILE_ID, Some("Spike Rectangle"))
        .expect("spike runs");
    assert!(report.contains("VERDICT: change NOT applied"), "{report}");
}

#[test]
fn an_error_answer_from_update_file_surfaces_the_penpot_error() {
    let counter = Arc::new(AtomicUsize::new(0));
    let inner = Arc::clone(&counter);
    let http = Arc::new(RecordingHttp::new(move |_request: &PenpotRequest| {
        let index = inner.fetch_add(1, Ordering::SeqCst);
        if index == 0 {
            return Ok(PenpotResponse {
                status: 200,
                body: file(12, "Rectangle 1"),
            });
        }
        Ok(PenpotResponse {
            status: 400,
            body: json!({ "type": "validation", "code": "invalid-params", "hint": "bad change" }),
        })
    }));
    let error = spike::run(http.as_ref(), &config(), FILE_ID, Some("X")).expect_err("update fails");
    assert_eq!(error.code, ErrorCode::UpstreamFailed);
    assert!(!error.retryable);
    assert!(error.text().contains("invalid-params"), "{}", error.text());
}

#[test]
fn a_transport_failure_is_reported_as_unavailable() {
    let http = Arc::new(RecordingHttp::failing(TransportError::Unavailable(
        "no route".to_string(),
    )));
    let error = spike::run(http.as_ref(), &config(), FILE_ID, None).expect_err("transport fails");
    assert_eq!(error.code, ErrorCode::TransportUnavailable);
}

#[test]
fn the_penpot_dispatcher_tool_path_is_unaffected() {
    let http = Arc::new(RecordingHttp::ok(file(1, "Rectangle 1")));
    let used = dispatcher(&http);
    let _ = used;
    // `PenpotHttp` stays object safe: the spike uses the same port.
    let _port: &dyn PenpotHttp = http.as_ref();
}
