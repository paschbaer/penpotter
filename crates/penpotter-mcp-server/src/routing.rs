//! Routing dispatcher: forwards each tool call to the child that owns the tool
//! name, so the composition root can combine the server identity tool with a
//! backend dispatcher without either knowing about the other.

use std::sync::Arc;

use penpotter_core::progress::ProgressSink;
use penpotter_core::ToolDispatcher;
use serde_json::Value;

/// Sends the listed tool names to `primary` and everything else to `fallback`.
pub struct RoutingDispatcher {
    primary: Arc<dyn ToolDispatcher>,
    primary_tools: Vec<&'static str>,
    fallback: Arc<dyn ToolDispatcher>,
}

impl RoutingDispatcher {
    pub fn new(
        primary: Arc<dyn ToolDispatcher>,
        primary_tools: Vec<&'static str>,
        fallback: Arc<dyn ToolDispatcher>,
    ) -> Self {
        Self {
            primary,
            primary_tools,
            fallback,
        }
    }
}

impl ToolDispatcher for RoutingDispatcher {
    fn call(&self, name: &str, args: &Value, meta: &Value, sink: Option<ProgressSink>) -> Value {
        if self.primary_tools.contains(&name) {
            self.primary.call(name, args, meta, sink)
        } else {
            self.fallback.call(name, args, meta, sink)
        }
    }
}
