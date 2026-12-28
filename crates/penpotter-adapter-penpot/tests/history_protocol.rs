//! File-history (snapshot) protocol scenarios over a fake transport: the RPC
//! name probe, the snapshot listing, a saved-version read, the restore
//! parameter probe and the restore round trip with a read-back.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use penpotter_adapter_penpot::{history, PenpotConfig, PenpotRequest, PenpotResponse};
use penpotter_core::ErrorCode;
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const SHAPE_ID: &str = "33333333-3333-4333-8333-333333333333";
const SNAPSHOT_ID: &str = "44444444-4444-4444-8444-444444444444";

fn config() -> PenpotConfig {
    PenpotConfig::new("https://penpot.test", "tok-123")
}

/// A `get-file` answer with one page, a root frame and one rectangle.
fn file(revn: u64) -> Value {
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": {
            "pagesIndex": {
                PAGE_ID: {
                    "name": "Page 1",
                    "objects": {
                        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
                        ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame" },
                        SHAPE_ID: {
                            "id": SHAPE_ID, "type": "rect", "name": "Rect 1",
                            "x": 5, "y": 6, "width": 7, "height": 8
                        }
                    }
                }
            }
        }
    })
}

#[test]
fn the_history_probe_reports_status_and_body_per_candidate() {
    let http = RecordingHttp::status(
        400,
        json!({ "type": "validation", "code": "params-validation" }),
    );
    let report = history::probe_history_rpcs(&http, &config());
    let lines: Vec<&str> = report.lines().collect();
    assert_eq!(lines.len(), 15, "{report}");
    for line in &lines {
        assert!(line.contains(" -> HTTP 400 "), "{line}");
    }
    assert!(
        report.contains("restore-file-snapshot -> HTTP 400"),
        "{report}"
    );
    assert!(report.contains("get-file-snapshots -> HTTP 400"), "{report}");
}

#[test]
fn list_snapshots_asks_for_the_file_and_prints_the_versions() {
    let http = RecordingHttp::ok(json!([{
        "id": SNAPSHOT_ID,
        "revn": 62,
        "label": "internal/snapshot/62",
        "createdBy": "system"
    }]));
    let report = history::list_snapshots(&http, &config(), FILE_ID).expect("listing works");
    assert!(report.contains("internal/snapshot/62"), "{report}");
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].url.ends_with("/get-file-snapshots"), "{}", calls[0].url);
    assert_eq!(calls[0].body, json!({ "file-id": FILE_ID }));
}

#[test]
fn the_restore_parameter_probe_names_only_the_file_id() {
    let http = RecordingHttp::status(
        400,
        json!({ "hint": "invalid params for restore-file-snapshot (id)" }),
    );
    let report = history::restore_snapshot_params(&http, &config(), FILE_ID)
        .expect("the probe prints the validation answer");
    assert!(report.contains("HTTP 400"), "{report}");
    assert!(report.contains("invalid params for restore-file-snapshot (id)"), "{report}");
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].url.ends_with("/restore-file-snapshot"), "{}", calls[0].url);
    assert_eq!(calls[0].body, json!({ "file-id": FILE_ID }));
}

#[test]
fn inspect_snapshot_summarizes_the_saved_version() {
    let http = RecordingHttp::ok(file(62));
    let report =
        history::inspect_snapshot(&http, &config(), FILE_ID, SNAPSHOT_ID).expect("snapshot reads");
    assert!(report.contains("revn=62"), "{report}");
    assert!(report.contains("pages=1"), "{report}");
    assert!(report.contains("shapes=2"), "{report}");
    assert!(report.contains("name=\"Page 1\""), "{report}");
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].url.ends_with("/get-file-snapshot"), "{}", calls[0].url);
    assert_eq!(
        calls[0].body,
        json!({ "file-id": FILE_ID, "id": SNAPSHOT_ID })
    );
}

#[test]
fn an_unknown_snapshot_surfaces_the_penpot_error() {
    let http = RecordingHttp::status(404, json!({ "type": "not-found" }));
    let error = history::inspect_snapshot(&http, &config(), FILE_ID, SNAPSHOT_ID)
        .expect_err("a 404 is an error");
    assert_eq!(error.code, ErrorCode::UpstreamFailed);
}

/// A transport that answers get-file, restore-file-snapshot, get-file in
/// order: the restore reports HTTP 204 and the read-back shows the new revn.
fn restore_sequence() -> (Arc<RecordingHttp>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let index = counter.fetch_add(1, Ordering::SeqCst);
        let (status, body) = match index {
            0 => (200, file(68)),
            1 => {
                assert!(
                    request.url.ends_with("/restore-file-snapshot"),
                    "{}",
                    request.url
                );
                (204, Value::Null)
            }
            _ => (200, file(69)),
        };
        Ok(PenpotResponse { status, body })
    }));
    (http, calls)
}

#[test]
fn restore_snapshot_sends_the_snapshot_and_reads_the_file_back() {
    let (http, calls) = restore_sequence();
    let report = history::restore_snapshot(http.as_ref(), &config(), FILE_ID, SNAPSHOT_ID)
        .expect("restore runs");
    assert!(report.contains("before: revn=68"), "{report}");
    assert!(report.contains("HTTP 204"), "{report}");
    assert!(report.contains("after: revn=69"), "{report}");
    assert!(report.contains("pages=1"), "{report}");
    assert!(report.contains("shapes=2"), "{report}");
    assert_eq!(calls.load(Ordering::SeqCst), 3, "read, restore, read back");
}

#[test]
fn restore_snapshot_sends_the_file_id_and_the_snapshot_id() {
    let (http, _) = restore_sequence();
    history::restore_snapshot(http.as_ref(), &config(), FILE_ID, SNAPSHOT_ID)
        .expect("restore runs");
    let sent = http.calls();
    assert_eq!(sent.len(), 3);
    assert_eq!(
        sent[1].body,
        json!({ "file-id": FILE_ID, "id": SNAPSHOT_ID })
    );
}

#[test]
fn a_rejected_restore_reads_the_file_again_and_reports_the_same_revn() {
    let counter = Arc::new(AtomicUsize::new(0));
    let inner = Arc::clone(&counter);
    let http = RecordingHttp::new(move |request: &PenpotRequest| {
        let index = inner.fetch_add(1, Ordering::SeqCst);
        let (status, body) = match index {
            0 => (200, file(68)),
            1 => {
                assert!(request.url.ends_with("/restore-file-snapshot"));
                (400, json!({ "type": "validation", "code": "params-validation" }))
            }
            _ => (200, file(68)),
        };
        Ok(PenpotResponse { status, body })
    });
    let report = history::restore_snapshot(&http, &config(), FILE_ID, SNAPSHOT_ID)
        .expect("a rejected restore still reports");
    assert!(report.contains("HTTP 400"), "{report}");
    assert!(report.contains("before: revn=68"), "{report}");
    assert!(report.contains("after: revn=68"), "{report}");
}
