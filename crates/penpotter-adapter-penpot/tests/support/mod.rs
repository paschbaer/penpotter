//! In-test fake transport: records every request and answers from a canned
//! responder. No network, no TLS.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::{PenpotConfig, PenpotDispatcher, PenpotHttp, PenpotRequest, PenpotResponse, TransportError};
use serde_json::Value;

type Responder = dyn Fn(&PenpotRequest) -> Result<PenpotResponse, TransportError> + Send + Sync;

/// Fake [`PenpotHttp`]: records calls and answers through its responder.
pub struct RecordingHttp {
    calls: Mutex<Vec<PenpotRequest>>,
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
