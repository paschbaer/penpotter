//! Streamable-HTTP progress plumbing.
//!
//! The engine projects gate progress into [`ProgressEvent`]s; this module is
//! the transport side: it turns them into JSON-RPC `notifications/progress`
//! payloads, queues them on a bounded channel (best-effort, drop on overflow)
//! and remembers the last frame so the SSE response can repeat it as a
//! heartbeat while a single gate runs long.
//!
//! Deliberately out of scope: HTTP/SSE framing (the caller wraps each payload
//! in an `event: message` frame) and any engine coupling — the sink is
//! installed once per request and dies with the dispatch.

use std::sync::{Arc, Mutex};

use penpotter_core::progress::{ProgressEvent, ProgressSink, ProgressSinkFactory};
use serde_json::{json, Value};
use tokio::sync::mpsc;

/// Bounded queue depth: progress is best-effort, a slow client must never
/// block the gate run.
pub const CHANNEL_CAPACITY: usize = 8;

/// The consumer side of one request's progress queue.
pub struct ProgressStream {
    rx: mpsc::Receiver<String>,
    last: Arc<Mutex<Option<String>>>,
}

/// Creates the per-request factory/sink pair and its consumer.
pub fn progress_stream() -> (ProgressSinkFactory, ProgressStream) {
    let (tx, rx) = mpsc::channel::<String>(CHANNEL_CAPACITY);
    let last: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let factory: ProgressSinkFactory = {
        let last = Arc::clone(&last);
        Arc::new(move |token: Value| -> ProgressSink {
            let tx = tx.clone();
            let last = Arc::clone(&last);
            Arc::new(move |event: ProgressEvent| {
                let payload = progress_notification(&token, &event);
                // Non-panicking and non-blocking by construction: a poisoned
                // lock is ignored and a full queue drops the event.
                if let Ok(mut slot) = last.lock() {
                    *slot = Some(payload.clone());
                }
                let _ = tx.try_send(payload);
            })
        })
    };
    (factory, ProgressStream { rx, last })
}

impl ProgressStream {
    /// Awaits the next queued frame; `None` once every sink clone is gone.
    pub async fn recv(&mut self) -> Option<String> {
        self.rx.recv().await
    }

    /// Drains frames that are already queued (used before the final response).
    pub fn try_recv(&mut self) -> Option<String> {
        self.rx.try_recv().ok()
    }

    /// Drains everything currently queued, in emission order.
    pub fn drain(&mut self) -> Vec<String> {
        let mut frames = Vec::new();
        while let Some(payload) = self.try_recv() {
            frames.push(payload);
        }
        frames
    }

    /// Handle for the heartbeat: the last frame the sink produced, if any.
    pub fn last_handle(&self) -> Arc<Mutex<Option<String>>> {
        Arc::clone(&self.last)
    }
}

/// Renders the MCP notification payload for one projected event.
pub fn progress_notification(token: &Value, event: &ProgressEvent) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/progress",
        "params": {
            "progressToken": token,
            "progress": event.progress,
            "total": event.total,
            "message": event.message,
        },
    })
    .to_string()
}
