//! Stub dispatcher for the P1 scaffold: the only wired tool is
//! `penpotter_info`, which reports the server identity. The Penpot REST
//! adapter replaces this at the composition root in P2.

use penpotter_core::progress::ProgressSink;
use penpotter_core::{ErrorCode, PenpotterError, ToolDispatcher};
use serde_json::{json, Value};

use crate::startup::{SERVER_NAME, SERVER_VERSION};

/// Answers `penpotter_info` and nothing else.
pub struct StubDispatcher {
    transport: &'static str,
}

impl StubDispatcher {
    pub fn new(transport: &'static str) -> Self {
        Self { transport }
    }

    fn info(&self, sink: Option<ProgressSink>) -> Value {
        let first = sink.clone();
        if let Some(sink) = first {
            sink(penpotter_core::ProgressEvent::new(0, 1, "info: started"));
        }
        let result = json!({
            "content": [{
                "type": "text",
                "text": json!({
                    "name": SERVER_NAME,
                    "version": SERVER_VERSION,
                    "transport": self.transport,
                })
                .to_string(),
            }],
        });
        if let Some(sink) = sink {
            sink(penpotter_core::ProgressEvent::new(1, 1, "info: finished"));
        }
        result
    }
}

impl ToolDispatcher for StubDispatcher {
    fn call(&self, name: &str, _args: &Value, _meta: &Value, sink: Option<ProgressSink>) -> Value {
        match name {
            "penpotter_info" => self.info(sink),
            other => PenpotterError::new(
                ErrorCode::ToolNotFound,
                format!("tool {other} is not implemented by the P1 scaffold"),
                false,
            )
            .to_tool_result(),
        }
    }
}
