//! Snapshot restore tool scenario (History context): `penpot_restore_snapshot`
//! wraps the restore-file-snapshot RPC with the usual read → restore → read.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotRequest, PenpotResponse};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const RECT_ID: &str = "33333333-3333-4333-8333-333333333333";
const SNAPSHOT_ID: &str = "44444444-4444-4444-8444-444444444444";

fn file(revn: u64) -> Value {
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": {
            ROOT_ID: {
                "id": ROOT_ID, "type": "frame", "name": "Root Frame",
                "shapes": [RECT_ID]
            },
            RECT_ID: {
                "id": RECT_ID, "type": "rect", "name": "Rectangle",
                "pageId": PAGE_ID, "parentId": ROOT_ID, "frameId": ROOT_ID,
                "x": 10, "y": 20, "width": 30, "height": 40, "rotation": 0
            }
        } } } }
    })
}

fn stateful() -> (Arc<Mutex<u64>>, Arc<RecordingHttp>) {
    let state = Arc::new(Mutex::new(12u64));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut revn = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(*revn),
            });
        }
        assert!(request.url.ends_with("/restore-file-snapshot"), "{}", request.url);
        *revn += 1;
        Ok(PenpotResponse {
            status: 204,
            body: Value::Null,
        })
    }));
    (state, http)
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn restore_snapshot_reads_restores_and_reads_back() {
    let (state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_restore_snapshot",
        &json!({ "fileId": FILE_ID, "snapshotId": SNAPSHOT_ID }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["snapshotId"], json!(SNAPSHOT_ID));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));
    assert_eq!(payload["pagesBefore"], json!(1));
    assert_eq!(payload["pagesAfter"], json!(1));
    assert_eq!(payload["shapesBefore"], json!(2));
    assert_eq!(payload["shapesAfter"], json!(2));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "read -> restore -> read");
    assert!(calls[0].url.ends_with("/get-file"));
    assert!(calls[1].url.ends_with("/restore-file-snapshot"));
    assert_eq!(calls[1].body["file-id"], json!(FILE_ID));
    assert_eq!(calls[1].body["id"], json!(SNAPSHOT_ID));
    assert!(calls[2].url.ends_with("/get-file"));
    assert_eq!(*state.lock().expect("state"), 13);
}

#[test]
fn restore_snapshot_maps_a_failing_restore_to_the_typed_error() {
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(12),
            });
        }
        Ok(PenpotResponse {
            status: 500,
            body: json!({ "type": "assertion" }),
        })
    }));
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_restore_snapshot",
        &json!({ "fileId": FILE_ID, "snapshotId": "unknown-snapshot" }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("upstream.error"), "{text}");
    assert!(text.contains("restore-file-snapshot"), "{text}");
    assert_eq!(http.calls().len(), 2, "no read-back after a failed restore");
}

#[test]
fn restore_snapshot_requires_both_ids_without_a_request() {
    let (_state, http) = stateful();
    let result = support::dispatcher(Arc::clone(&http)).call(
        "penpot_restore_snapshot",
        &json!({ "fileId": FILE_ID }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("missing required argument snapshotId"));
    assert!(http.calls().is_empty());
}
