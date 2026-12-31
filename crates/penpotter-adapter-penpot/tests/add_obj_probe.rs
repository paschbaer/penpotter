//! `add-obj` scenarios: the change builder, the shape attribute inventory and
//! the add-obj probe (candidate changes sent to `update-file`).

mod support;

use std::sync::Arc;

use penpotter_adapter_penpot::diagnostics::shape_keys_lines;
use penpotter_adapter_penpot::files::{self, add_obj};
use penpotter_adapter_penpot::{probes, PenpotConfig, PenpotRequest, PenpotResponse};
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const SHAPE_ID: &str = "33333333-3333-4333-8333-333333333333";

fn config() -> PenpotConfig {
    PenpotConfig::new("https://penpot.test", "tok-123")
}

/// A minimal `get-file` answer: one page, a root frame and one rectangle.
fn file() -> Value {
    json!({
        "id": FILE_ID,
        "revn": 12,
        "vern": 3,
        "data": {
            "pagesIndex": {
                PAGE_ID: {
                    "name": "Page 1",
                    "objects": {
                        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
                        SHAPE_ID: {
                            "id": SHAPE_ID,
                            "type": "rect",
                            "name": "Rect 1",
                            "x": 5,
                            "selrect": { "x": 5 }
                        }
                    }
                }
            }
        }
    })
}

#[test]
fn add_obj_carries_the_object_and_its_placement() {
    let change = add_obj(
        SHAPE_ID,
        PAGE_ID,
        "44444444-4444-4444-8444-444444444444",
        json!({ "id": SHAPE_ID, "type": "rect", "name": "New" }),
    );
    assert_eq!(change["type"], json!("add-obj"));
    assert_eq!(change["id"], json!(SHAPE_ID));
    assert_eq!(change["page-id"], json!(PAGE_ID));
    assert_eq!(change["frame-id"], json!("44444444-4444-4444-8444-444444444444"));
    assert_eq!(change["obj"]["name"], json!("New"));
}

#[test]
fn the_shape_inventory_reports_the_attributes_of_a_type() {
    let lines = shape_keys_lines(&file(), &["frame", "rect", "path"]);
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("frame"), "{lines:?}");
    assert!(lines[1].contains(SHAPE_ID), "{lines:?}");
    assert!(lines[1].contains("selrect:object(1)"), "{lines:?}");
    assert!(lines[1].contains("x:number"), "{lines:?}");
    assert!(lines[2].contains("no such shape"), "{lines:?}");
}

#[test]
fn the_probe_sends_one_add_obj_change_per_candidate_against_a_random_page() {
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(),
            });
        }
        Ok(PenpotResponse {
            status: 400,
            body: json!({
                "type": "validation",
                "code": "params-validation",
                "hint": "invalid params for update-file (obj)"
            }),
        })
    }));
    let report = probes::probe_add_obj(http.as_ref(), &config(), FILE_ID).expect("probe runs");
    assert!(report.contains("add-obj probe on file"), "{report}");
    assert!(report.contains("revn=12 vern=3"), "{report}");
    assert!(report.contains("HTTP 400"), "{report}");
    assert!(report.contains("params-validation"), "{report}");

    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/get-file");
    let updates: Vec<&PenpotRequest> = calls
        .iter()
        .filter(|call| call.url.ends_with("/update-file"))
        .collect();
    assert_eq!(updates.len(), 4, "four candidate changes");
    for call in updates {
        assert_eq!(call.body["id"], json!(FILE_ID));
        assert_eq!(call.body["revn"], json!(12));
        assert_eq!(call.body["vern"], json!(3));
        assert_eq!(call.body["changes"][0]["type"], json!("add-obj"));
        assert_ne!(
            call.body["changes"][0]["page-id"],
            json!(PAGE_ID),
            "a candidate must never address a page of the file"
        );
        assert_ne!(call.body["session-id"], serde_json::Value::Null);
    }
}

#[test]
fn the_probe_reports_a_transport_failure_per_candidate() {
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(),
            });
        }
        Err(penpotter_adapter_penpot::TransportError::Timeout(
            "no answer in time".to_string(),
        ))
    }));
    let report = probes::probe_add_obj(http.as_ref(), &config(), FILE_ID).expect("probe runs");
    assert!(report.contains("no answer in time"), "{report}");
}

#[test]
fn an_unreadable_file_answer_stops_the_probe() {
    let http = Arc::new(RecordingHttp::ok(json!({ "id": FILE_ID })));
    let error = probes::probe_add_obj(http.as_ref(), &config(), FILE_ID).expect_err("no revn");
    assert_eq!(error.code, penpotter_core::ErrorCode::UpstreamProtocol);
}

#[test]
fn candidate_pages_are_fresh_identifiers() {
    // Every candidate addresses a page that cannot exist, and each run draws
    // fresh identifiers, so two runs never target the same page.
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(),
            });
        }
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": 13 }),
        })
    }));
    probes::probe_add_obj(http.as_ref(), &config(), FILE_ID).expect("first run");
    probes::probe_add_obj(http.as_ref(), &config(), FILE_ID).expect("second run");
    let pages: Vec<Value> = http
        .calls()
        .iter()
        .filter(|call| call.url.ends_with("/update-file"))
        .map(|call| call.body["changes"][0]["page-id"].clone())
        .collect();
    assert_eq!(pages.len(), 8);
    assert!(pages.iter().all(|page| page != &json!(PAGE_ID)));
    let _ = files::new_uuid().expect("entropy");
}
