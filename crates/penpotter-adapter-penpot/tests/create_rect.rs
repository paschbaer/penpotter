//! `add-obj` round trip scenarios: the rectangle object map, the root frame
//! lookup, the `del-obj` change and the create → read back → remove flow over
//! a fake transport.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::files::{del_obj, first_page_with_root, root_frame_id};
use penpotter_adapter_penpot::objects::{rect_object, RectBox};
use penpotter_adapter_penpot::{spike, PenpotConfig, PenpotRequest, PenpotResponse};
use serde_json::{json, Value};

use support::RecordingHttp;

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const SHAPE_ID: &str = "33333333-3333-4333-8333-333333333333";

fn config() -> PenpotConfig {
    PenpotConfig::new("https://penpot.test", "tok-123")
}

/// A `get-file` answer with one page, a root frame and one rectangle. When
/// `added` is given it is part of the page and listed by the root frame.
fn file(revn: u64, added: Option<Value>) -> Value {
    let mut objects = json!({
        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
        ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [] },
        SHAPE_ID: { "id": SHAPE_ID, "type": "rect", "name": "Rect 1",
                    "x": 5, "y": 6, "width": 7, "height": 8 }
    });
    if let Some(shape) = added {
        let id = shape["id"].as_str().unwrap_or_default().to_string();
        let map = objects.as_object_mut().expect("object map");
        map.insert(id.clone(), shape);
        let root = map
            .get_mut(ROOT_ID)
            .and_then(Value::as_object_mut)
            .expect("root frame");
        root.insert("shapes".to_string(), json!([id]));
    }
    json!({
        "id": FILE_ID,
        "revn": revn,
        "vern": 3,
        "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": objects } } }
    })
}

#[test]
fn rect_object_carries_the_geometry_and_the_parent() {
    let obj = rect_object(
        SHAPE_ID,
        PAGE_ID,
        ROOT_ID,
        "probe",
        RectBox {
            x: 4.0,
            y: 6.0,
            width: 20.0,
            height: 10.0,
        },
    );
    assert_eq!(obj["type"], json!("rect"));
    assert_eq!(obj["name"], json!("probe"));
    assert_eq!(obj["pageId"], json!(PAGE_ID));
    assert_eq!(obj["frameId"], json!(ROOT_ID));
    assert_eq!(obj["parentId"], json!(ROOT_ID));
    assert_eq!(obj["x"], json!(4.0));
    assert_eq!(obj["y"], json!(6.0));
    assert_eq!(obj["width"], json!(20.0));
    assert_eq!(obj["height"], json!(10.0));
    assert_eq!(obj["rotation"], json!(0));
    assert_eq!(obj["selrect"]["x1"], json!(4.0));
    assert_eq!(obj["selrect"]["x2"], json!(24.0));
    assert_eq!(obj["selrect"]["y2"], json!(16.0));
    assert_eq!(obj["points"][2], json!({ "x": 24.0, "y": 16.0 }));
    assert_eq!(
        obj["transform"],
        json!({ "a": 1, "b": 0, "c": 0, "d": 1, "e": 0, "f": 0 })
    );
    assert_eq!(obj["transformInverse"], obj["transform"]);
}

#[test]
fn del_obj_names_the_page_and_the_shape() {
    let change = del_obj(PAGE_ID, SHAPE_ID);
    assert_eq!(change["type"], json!("del-obj"));
    assert_eq!(change["id"], json!(SHAPE_ID));
    assert_eq!(change["page-id"], json!(PAGE_ID));
}

#[test]
fn the_root_frame_is_the_nil_uuid_frame_and_falls_back() {
    let page = json!({ "objects": {
        PAGE_ID: { "id": PAGE_ID, "type": "frame" },
        ROOT_ID: { "id": ROOT_ID, "type": "frame" },
        SHAPE_ID: { "id": SHAPE_ID, "type": "rect" }
    }});
    assert_eq!(root_frame_id(PAGE_ID, &page), ROOT_ID);

    let page_id_frame = json!({ "objects": { PAGE_ID: { "id": PAGE_ID, "type": "frame" } } });
    assert_eq!(root_frame_id(PAGE_ID, &page_id_frame), PAGE_ID);

    let other = json!({ "objects": { "frame-a": { "id": "frame-a", "type": "frame" } } });
    assert_eq!(root_frame_id(PAGE_ID, &other), "frame-a");

    let empty = json!({ "objects": {} });
    assert_eq!(root_frame_id(PAGE_ID, &empty), PAGE_ID);
}

#[test]
fn the_first_page_with_its_root_frame_is_where_a_new_shape_goes() {
    let (page, frame) = first_page_with_root(&file(12, None))
        .expect("file reads")
        .expect("one page");
    assert_eq!(page, PAGE_ID);
    assert_eq!(frame, ROOT_ID);
}

#[test]
fn create_rect_adds_reads_back_and_removes_the_shape() {
    /// What the fake file holds: its revision and the last added object.
    #[derive(Default)]
    struct FakeFile {
        revn: u64,
        added: Option<Value>,
    }
    let state = Arc::new(Mutex::new(FakeFile {
        revn: 12,
        added: None,
    }));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            let state = responder_state.lock().expect("state");
            return Ok(PenpotResponse {
                status: 200,
                body: file(state.revn, state.added.clone()),
            });
        }
        let change = &request.body["changes"][0];
        let mut state = responder_state.lock().expect("state");
        match change["type"].as_str() {
            Some("add-obj") => {
                state.revn += 1;
                state.added = Some(change["obj"].clone());
            }
            Some("del-obj") => {
                state.revn += 1;
                state.added = None;
            }
            other => {
                return Ok(PenpotResponse {
                    status: 400,
                    body: json!({ "hint": format!("unexpected change: {other:?}") }),
                })
            }
        }
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": state.revn }),
        })
    }));

    let report = spike::create_rect(http.as_ref(), &config(), FILE_ID).expect("round trip runs");
    assert!(report.contains("add-obj on file"), "{report}");
    assert!(report.contains("revn=12 vern=3"), "{report}");
    assert!(report.contains("read-back: revn=13 shape present"), "{report}");
    assert!(report.contains("geometry matches"), "{report}");
    assert!(report.contains("parent frame lists the new shape: true"), "{report}");
    assert!(report.contains("read-back: revn=14 shape present: no"), "{report}");
    assert!(
        report.contains("VERDICT: add-obj created the rectangle with the sent geometry"),
        "{report}"
    );

    let calls = http.calls();
    assert_eq!(calls.len(), 5, "read → add → read → delete → read");
    let add = &calls[1].body;
    assert_eq!(add["id"], json!(FILE_ID));
    assert_eq!(add["revn"], json!(12));
    assert_eq!(add["vern"], json!(3));
    assert!(add["session-id"].is_string(), "{add}");
    assert_eq!(add["changes"][0]["type"], json!("add-obj"));
    assert_eq!(add["changes"][0]["page-id"], json!(PAGE_ID));
    assert_eq!(add["changes"][0]["frame-id"], json!(ROOT_ID));
    assert_eq!(add["changes"][0]["obj"]["type"], json!("rect"));
    assert_eq!(add["changes"][0]["obj"]["width"], json!(120.0));
    assert_eq!(add["changes"][0]["obj"]["height"], json!(80.0));

    let delete = &calls[3].body;
    assert_eq!(delete["revn"], json!(13), "the delete uses the revision just read");
    assert_eq!(delete["changes"][0]["type"], json!("del-obj"));
    assert_eq!(delete["changes"][0]["id"], add["changes"][0]["id"]);
    assert_eq!(delete["changes"][0]["page-id"], json!(PAGE_ID));
}

#[test]
fn a_shape_that_does_not_show_up_is_reported_as_a_failure() {
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(12, None),
            });
        }
        Ok(PenpotResponse {
            status: 200,
            body: json!({ "revn": 13 }),
        })
    }));
    let report = spike::create_rect(http.as_ref(), &config(), FILE_ID).expect("runs");
    assert!(report.contains("is NOT in the file"), "{report}");
    assert!(
        report.contains("VERDICT: add-obj did not create the shape"),
        "{report}"
    );
    assert_eq!(http.calls().len(), 3, "no delete after a missing shape");
}

#[test]
fn a_rejected_add_obj_surfaces_the_penpot_error() {
    let http = Arc::new(RecordingHttp::new(|request: &PenpotRequest| {
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: file(12, None),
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
    let error = spike::create_rect(http.as_ref(), &config(), FILE_ID).expect_err("rejected");
    assert!(error.text().contains("update-file"), "{}", error.text());
    assert!(error.text().contains("invalid params"), "{}", error.text());
    assert_eq!(http.calls().len(), 2, "no read back after a rejected change");
}
