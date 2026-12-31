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


/// The canonical ids the change-protocol fakes answer with.
pub const TEST_FILE_ID: &str = "11111111-1111-4111-8111-111111111111";
pub const TEST_PAGE_ID: &str = "22222222-2222-4222-8222-222222222222";
pub const TEST_ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";

/// A stateful fake of the change protocol for the structure tests: `get-file`
/// answers the current object map under `TEST_FILE_ID`/`TEST_PAGE_ID`, and
/// `update-file` applies `add-obj`, `mod-obj` and `mov-objects` the way
/// Penpot does — a new object's stored parent comes from the change's
/// `parent-id`/`frame-id` and the id is appended to that parent's `shapes`
/// list; `mov-objects` reparents the listed ids, updates their `parentId` and
/// `frameId`, removes them from the old parents' lists and inserts them into
/// the new parent's list (at `index` when given).
pub fn structure_state(
    objects: Value,
) -> (Arc<Mutex<(u64, Value)>>, Arc<RecordingHttp>) {
    let state = Arc::new(Mutex::new((12u64, objects)));
    let responder_state = Arc::clone(&state);
    let http = Arc::new(RecordingHttp::new(move |request: &PenpotRequest| {
        let mut state = responder_state.lock().expect("state");
        if request.url.ends_with("/get-file") {
            return Ok(PenpotResponse {
                status: 200,
                body: serde_json::json!({
                    "id": TEST_FILE_ID,
                    "revn": state.0,
                    "vern": 3,
                    "data": { "pagesIndex": { TEST_PAGE_ID: {
                        "name": "Page 1", "objects": state.1
                    } } }
                }),
            });
        }
        for change in &changes_of(request) {
            match change["type"].as_str() {
                Some("mod-obj") => {
                    let id = change["id"].as_str().expect("shape id");
                    let shape = state.1.get_mut(id).expect("stored shape");
                    for op in change["operations"].as_array().expect("operations") {
                        let key = stored_attr(op["attr"].as_str().expect("attr"));
                        shape[key.as_str()] = op["val"].clone();
                    }
                }
                Some("add-obj") => {
                    let id = change["id"].as_str().expect("shape id").to_string();
                    let frame_id = change["frame-id"]
                        .as_str()
                        .unwrap_or(TEST_ROOT_ID)
                        .to_string();
                    let parent = change["parent-id"]
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| frame_id.clone());
                    let mut object = change["obj"].clone();
                    object["id"] = serde_json::json!(id);
                    object["parentId"] = serde_json::json!(parent);
                    object["frameId"] = serde_json::json!(frame_id);
                    let objects = state.1.as_object_mut().expect("objects");
                    objects.insert(id.clone(), object);
                    let list = objects
                        .get_mut(&parent)
                        .unwrap_or_else(|| panic!("stored parent {parent}"))
                        .get_mut("shapes")
                        .and_then(Value::as_array_mut)
                        .unwrap_or_else(|| panic!("parent {parent} has no shapes list"));
                    if !list.iter().any(|child| child.as_str() == Some(id.as_str())) {
                        list.push(serde_json::json!(id));
                    }
                }
                Some("mov-objects") => {
                    let parent_id = change["parent-id"].as_str().expect("parent id").to_string();
                    let ids: Vec<String> = change["shapes"]
                        .as_array()
                        .expect("shapes")
                        .iter()
                        .filter_map(|id| id.as_str().map(str::to_string))
                        .collect();
                    let index = change["index"].as_u64();
                    let objects = state.1.as_object_mut().expect("objects");
                    let parent = objects.get(&parent_id).cloned().expect("stored parent");
                    let frame_id = if parent["type"] == serde_json::json!("frame") {
                        parent_id.clone()
                    } else {
                        parent["frameId"]
                            .as_str()
                            .unwrap_or(TEST_ROOT_ID)
                            .to_string()
                    };
                    for id in &ids {
                        let old = objects
                            .get(id)
                            .and_then(|shape| shape.get("parentId"))
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        if let Some(old) = old.filter(|old| old != &parent_id) {
                            if let Some(list) = objects
                                .get_mut(&old)
                                .and_then(|parent| parent.get_mut("shapes"))
                                .and_then(Value::as_array_mut)
                            {
                                list.retain(|child| child.as_str() != Some(id.as_str()));
                            }
                        }
                        let shape = objects.get_mut(id).expect("moved shape");
                        shape["parentId"] = serde_json::json!(parent_id);
                        shape["frameId"] = serde_json::json!(frame_id);
                    }
                    let list = objects
                        .get_mut(&parent_id)
                        .and_then(|parent| parent.get_mut("shapes"))
                        .and_then(Value::as_array_mut)
                        .expect("parent shapes");
                    list.retain(|child| !ids.iter().any(|id| child.as_str() == Some(id.as_str())));
                    match index {
                        Some(at) => {
                            for (offset, id) in ids.iter().enumerate() {
                                let position = (at as usize + offset).min(list.len());
                                list.insert(position, serde_json::json!(id));
                            }
                        }
                        None => list.extend(ids.iter().map(|id| serde_json::json!(id))),
                    }
                }
                other => panic!("unexpected change {other:?}"),
            }
        }
        state.0 += 1;
        Ok(PenpotResponse {
            status: 200,
            body: serde_json::json!({ "revn": state.0 }),
        })
    }));
    (state, http)
}
