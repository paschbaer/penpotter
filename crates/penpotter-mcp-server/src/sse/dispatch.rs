//! Message dispatcher port: the anti-corruption boundary between the legacy
//! SSE transport and the one proven wire dispatch. Handlers depend on the
//! trait, production wires [`WireDispatch`] over [`crate::wire`].

use std::sync::Arc;

use penpotter_core::progress::ProgressSinkFactory;
use penpotter_core::ToolDispatcher;
use serde_json::Value;

/// Dispatches one decoded JSON-RPC message; `None` means "notification,
/// nothing to answer" (the shared wire contract).
///
/// # Blocking contract
///
/// Implementations may block (a dispatcher owns its runtime), so callers MUST
/// invoke `dispatch` from `tokio::task::spawn_blocking` — never on an async
/// worker thread.
pub trait MessageDispatch: Send + Sync {
    fn dispatch(&self, msg: &Value, sink: Option<ProgressSinkFactory>) -> Option<Value>;
}

/// Production adapter over the shared wire dispatch. No second execution path:
/// the catalog and the dispatcher are the same handles the streamable-HTTP
/// transport uses.
pub struct WireDispatch {
    dispatcher: Arc<dyn ToolDispatcher>,
    tools: Value,
}

impl WireDispatch {
    pub fn new(dispatcher: Arc<dyn ToolDispatcher>, tools: Value) -> Self {
        Self { dispatcher, tools }
    }
}

impl MessageDispatch for WireDispatch {
    fn dispatch(&self, msg: &Value, sink: Option<ProgressSinkFactory>) -> Option<Value> {
        crate::wire::handle_request_with_progress(&self.tools, &self.dispatcher, msg, sink)
    }
}

#[cfg(test)]
#[path = "dispatch_tests.rs"]
mod tests;
