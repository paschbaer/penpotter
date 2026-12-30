//! In-test fake transport: records every request and answers from a canned
//! responder. No network, no TLS.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{
    PenpotConfig, PenpotDispatcher, PenpotHttp, PenpotRequest, PenpotResponse, RawRequest,
    TransportError,
};
use serde_json::Value;

type Responder = dyn Fn(&PenpotRequest) -> Result<PenpotResponse, TransportError> + Send + Sync;

/// Fake [`PenpotHttp`]: records calls and answers through its responder.
pub struct RecordingHttp {
    calls: Mutex<Vec<PenpotRequest>>,
    raw_calls: Mutex<Vec<RawRequest>>,
    responder: Box<Responder>,
}

impl RecordingHttp {
    pub fn new(
        responder: impl Fn(&PenpotRequest) -> Result<PenpotResponse, TransportError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            raw_calls: Mutex::new(Vec::new()),
            responder: Box::new(responder),
        }
    }

    /// Answers every call with HTTP 200 and the given body.
    pub fn ok(body: Value) -> Self {
        Self::new(move |_| {
            Ok(PenpotResponse {
                status: 200,
                body: body.clone(),
            })
        })
    }

    /// Answers every call with the given status and body.
    pub fn status(status: u16, body: Value) -> Self {
        Self::new(move |_| {
            Ok(PenpotResponse {
                status,
                body: body.clone(),
            })
        })
    }

    /// Fails every call with the given transport error.
    pub fn failing(error: TransportError) -> Self {
        Self::new(move |_| Err(error.clone()))
    }

    pub fn calls(&self) -> Vec<PenpotRequest> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl PenpotHttp for RecordingHttp {
    fn post_json(&self, request: &PenpotRequest) -> Result<PenpotResponse, TransportError> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(request.clone());
        (self.responder)(request)
    }

    /// A raw (multipart) upload answers a canned media object: the upload is
    /// the only raw request the tools send and they need its `id`.
    fn post_raw(&self, request: &RawRequest) -> Result<PenpotResponse, TransportError> {
        self.raw_calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(request.clone());
        Ok(PenpotResponse {
            status: 200,
            body: serde_json::json!({
                "id": "77777777-7777-4777-8777-777777777777",
                "name": "uploaded",
                "width": 1,
                "height": 1,
                "mtype": "image/png"
            }),
        })
    }
}

/// A dispatcher over the fake transport with test credentials.
pub fn dispatcher(http: Arc<RecordingHttp>) -> PenpotDispatcher {
    PenpotDispatcher::new(http, PenpotConfig::new("https://penpot.test", "tok-123"))
}

/// The text content of a tool result.
pub fn text_of(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .expect("text content")
        .to_string()
}

/// Whether the tool result carries `isError: true`.
pub fn is_error(result: &Value) -> bool {
    result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Decodes the Transit subset the adapter writes into plain JSON: the
/// `["^ ", key, value, ...]` maps become objects, `~:name` becomes `name`,
/// `~u<uuid>` becomes the uuid string and a tagged `["~#tag", rep]` keeps its
/// representation.
pub fn transit_to_json(value: &Value) -> Value {
    match value {
        Value::Array(items) => {
            if items.first().and_then(Value::as_str) == Some("^ ") {
                let mut map = serde_json::Map::new();
                let mut index = 1;
                while index + 1 < items.len() {
                    let key = match items[index].as_str() {
                        Some(text) => text.strip_prefix("~:").unwrap_or(text).to_string(),
                        None => format!("key{index}"),
                    };
                    map.insert(key, transit_to_json(&items[index + 1]));
                    index += 2;
                }
                Value::Object(map)
            } else if items.len() == 2
                && items[0]
                    .as_str()
                    .is_some_and(|tag| tag.starts_with("~#"))
            {
                transit_to_json(&items[1])
            } else {
                Value::Array(items.iter().map(transit_to_json).collect())
            }
        }
        Value::String(text) => {
            if let Some(uuid) = text.strip_prefix("~u") {
                Value::String(uuid.to_string())
            } else if let Some(word) = text.strip_prefix("~:") {
                Value::String(word.to_string())
            } else {
                Value::String(text.clone())
            }
        }
        other => other.clone(),
    }
}

/// The stored attribute name of a `mod-obj` `set`: Penpot keeps shape
/// attributes camelCase (`parent-id` is `parentId` in the JSON answer).
pub fn stored_attr(attr: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for ch in attr.chars() {
        if ch == '-' {
            upper = true;
            continue;
        }
        if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// The changes of one `update-file` request whatever its body encoding: a
/// JSON body carries `changes` under the key, a Transit body in the
/// `~:changes` entry of its `["^ ", ...]` map.
pub fn changes_of(request: &PenpotRequest) -> Vec<Value> {
    let decoded = match &request.body {
        Value::Object(_) => request.body.clone(),
        other => transit_to_json(other),
    };
    decoded
        .get("changes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}
