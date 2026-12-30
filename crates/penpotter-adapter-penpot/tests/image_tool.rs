//! Image creation scenarios: `penpot_create_image` uploads the image through
//! `upload-file-media-object` (a multipart body) and adds a rectangle whose
//! fill names the uploaded media object.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{
    PenpotConfig, PenpotDispatcher, PenpotHttp, PenpotRequest, PenpotResponse, RawRequest,
    TransportError,
};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

const FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
const PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";
const MEDIA_ID: &str = "66666666-6666-4666-8666-666666666666";

/// The eight bytes of a PNG signature; `PNG_BASE64` is their base64 form.
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
const PNG_BASE64: &str = "iVBORw0KGgo=";

/// A fake transport that records JSON requests and multipart uploads: the
/// upload answers a media object, the update-file stores the sent object.
struct FakeHttp {
    state: Mutex<(u64, Option<Value>)>,
    raw: Mutex<Vec<RawRequest>>,
    calls: Mutex<Vec<PenpotRequest>>,
}

impl FakeHttp {
    fn new() -> Self {
        Self {
            state: Mutex::new((12, None)),
            raw: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl PenpotHttp for FakeHttp {
    fn post_json(&self, request: &PenpotRequest) -> Result<PenpotResponse, TransportError> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(request.clone());
        let mut state = self.state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            let mut objects = json!({
                PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Root" },
                ROOT_ID: { "id": ROOT_ID, "type": "frame", "name": "Root Frame", "shapes": [] }
            });
            if let Some(stored) = state.1.clone() {
                let id = stored["id"].as_str().expect("stored id").to_string();
                objects[id] = stored;
            }
            return Ok(PenpotResponse {
                status: 200,
                body: json!({
                    "id": FILE_ID, "revn": state.0, "vern": 3,
                    "data": { "pagesIndex": { PAGE_ID: { "name": "Page 1", "objects": objects } } }
                }),
            });
        }
        if request.url.ends_with("/update-file") {
            let change = &request.body["changes"][0];
            assert_eq!(change["type"], json!("add-obj"));
            state.1 = Some(change["obj"].clone());
            state.0 += 1;
            return Ok(PenpotResponse {
                status: 200,
                body: json!({ "revn": state.0 }),
            });
        }
        panic!("unexpected request {}", request.url);
    }

    fn post_raw(&self, request: &RawRequest) -> Result<PenpotResponse, TransportError> {
        self.raw
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(request.clone());
        assert!(
            request.url.ends_with("/upload-file-media-object"),
            "unexpected raw request {}",
            request.url
        );
        Ok(PenpotResponse {
            status: 200,
            body: json!({
                "id": MEDIA_ID, "name": "logo.png", "width": 8, "height": 8,
                "mtype": "image/png"
            }),
        })
    }
}

fn dispatcher(http: Arc<FakeHttp>) -> PenpotDispatcher {
    PenpotDispatcher::new(http, PenpotConfig::new("https://penpot.test", "tok-123"))
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(&support::text_of(result)).expect("tool payload is JSON")
}

#[test]
fn create_image_uploads_then_adds_a_rect_with_an_image_fill() {
    let http = Arc::new(FakeHttp::new());
    let result = dispatcher(Arc::clone(&http)).call(
        "penpot_create_image",
        &json!({
            "fileId": FILE_ID, "name": "logo.png", "mimeType": "image/png",
            "data": PNG_BASE64, "x": 1.0, "y": 2.0, "width": 8.0, "height": 8.0
        }),
        &json!({}),
        None,
    );
    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    let payload = payload(&result);
    assert_eq!(payload["verified"], json!(true));
    assert_eq!(payload["mediaId"], json!(MEDIA_ID));
    assert_eq!(payload["mimeType"], json!("image/png"));
    assert_eq!(payload["revnBefore"], json!(12));
    assert_eq!(payload["revnAfter"], json!(13));

    let raw = http.raw.lock().expect("raw").clone();
    assert_eq!(raw.len(), 1, "one upload");
    assert!(
        raw[0].content_type.starts_with("multipart/form-data; boundary="),
        "{}",
        raw[0].content_type
    );
    let body = String::from_utf8_lossy(&raw[0].body).to_string();
    for marker in [
        "name=\"file-id\"",
        FILE_ID,
        "name=\"is-local\"",
        "name=\"name\"",
        "filename=\"logo.png\"",
        "name=\"content\"",
        "Content-Type: image/png",
    ] {
        assert!(body.contains(marker), "missing {marker} in {body}");
    }
    assert!(
        raw[0].body.windows(PNG.len()).any(|window| window == PNG),
        "the uploaded body carries the decoded bytes"
    );

    let calls = http.calls.lock().expect("calls").clone();
    assert_eq!(calls.len(), 3, "read -> add-obj -> read");
    let change = &calls[1].body["changes"][0];
    assert_eq!(change["obj"]["type"], json!("rect"));
    assert_eq!(change["obj"]["fills"][0]["fill-image"]["id"], json!(MEDIA_ID));
    assert_eq!(change["obj"]["fills"][0]["fill-image"]["mtype"], json!("image/png"));
    assert_eq!(change["obj"]["fills"][0]["fill-opacity"], json!(1));
}

#[test]
fn create_image_rejects_invalid_base64_without_a_request() {
    let http = Arc::new(FakeHttp::new());
    let result = dispatcher(Arc::clone(&http)).call(
        "penpot_create_image",
        &json!({
            "fileId": FILE_ID, "name": "logo.png", "data": "not base64!!",
            "x": 0.0, "y": 0.0, "width": 8.0, "height": 8.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("base64"), "{text}");
    assert!(http.raw.lock().expect("raw").is_empty(), "no upload");
    assert!(http.calls.lock().expect("calls").is_empty(), "no read");
}

#[test]
fn create_image_rejects_an_undeclared_argument_without_a_request() {
    let http = Arc::new(FakeHttp::new());
    let result = dispatcher(Arc::clone(&http)).call(
        "penpot_create_image",
        &json!({
            "fileId": FILE_ID, "name": "logo.png", "data": PNG_BASE64,
            "x": 0.0, "y": 0.0, "width": 8.0, "height": 8.0, "extra": true
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("unknown argument"));
    assert!(http.raw.lock().expect("raw").is_empty());
    assert!(http.calls.lock().expect("calls").is_empty());
}
#[test]
fn create_image_rejects_a_header_unsafe_name_and_an_invalid_mime() {
    let http = Arc::new(FakeHttp::new());
    let bad_name = dispatcher(Arc::clone(&http)).call(
        "penpot_create_image",
        &json!({
            "fileId": FILE_ID, "name": "evil\"\r\nX: y", "data": PNG_BASE64,
            "x": 0.0, "y": 0.0, "width": 8.0, "height": 8.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&bad_name));
    assert!(
        support::text_of(&bad_name).contains("quotes or control characters"),
        "{}",
        support::text_of(&bad_name)
    );

    let bad_mime = dispatcher(Arc::clone(&http)).call(
        "penpot_create_image",
        &json!({
            "fileId": FILE_ID, "name": "logo.png", "mimeType": "image/png; x=1",
            "data": PNG_BASE64, "x": 0.0, "y": 0.0, "width": 8.0, "height": 8.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&bad_mime));
    assert!(
        support::text_of(&bad_mime).contains("media type"),
        "{}",
        support::text_of(&bad_mime)
    );
    assert!(http.raw.lock().expect("raw").is_empty(), "no upload");
    assert!(http.calls.lock().expect("calls").is_empty(), "no read");
}

#[test]
fn create_image_rejects_oversized_data_before_decoding() {
    let http = Arc::new(FakeHttp::new());
    let huge = "A".repeat(6 * 1024 * 1024);
    let result = dispatcher(Arc::clone(&http)).call(
        "penpot_create_image",
        &json!({
            "fileId": FILE_ID, "name": "big.png", "data": huge,
            "x": 0.0, "y": 0.0, "width": 8.0, "height": 8.0
        }),
        &json!({}),
        None,
    );
    assert!(support::is_error(&result));
    assert!(
        support::text_of(&result).contains("too large"),
        "{}",
        support::text_of(&result)
    );
    assert!(http.raw.lock().expect("raw").is_empty(), "no upload");
}
