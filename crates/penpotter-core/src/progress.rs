//! Transport-agnostic progress projection: the value a tool call emits and the
//! sink a transport installs for one call. Framing (SSE, stdio lines) is the
//! transport's job and lives outside this crate.

use std::sync::Arc;

use serde_json::Value;

/// Observer installed for ONE tool call. It must be non-blocking and
/// non-panicking: it runs inside the dispatch of a running tool.
pub type ProgressSink = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

/// Builds the per-call sink from the request's progress token. Without a
/// factory no sink is installed and the dispatch behaves identically.
pub type ProgressSinkFactory = Arc<dyn Fn(Value) -> ProgressSink + Send + Sync>;

/// One progress step of a running tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressEvent {
    /// Number of completed steps (monotonically non-decreasing).
    pub progress: usize,
    /// Number of steps announced at call start.
    pub total: usize,
    /// Human-readable projection, e.g. "fetch: started".
    pub message: String,
}

impl ProgressEvent {
    pub fn new(progress: usize, total: usize, message: impl Into<String>) -> Self {
        Self {
            progress,
            total,
            message: message.into(),
        }
    }
}
