//! Streamable-HTTP progress plumbing (specs/007 T023).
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
/// block the gate run (FR-009).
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

#[cfg(test)]
mod tests {
    use super::*;

    fn event(progress: usize, total: usize, message: &str) -> ProgressEvent {
        ProgressEvent {
            progress,
            total,
            message: message.to_string(),
        }
    }

    #[test]
    fn notification_echoes_token_progress_total_and_message() {
        let payload = progress_notification(&json!("verify-1"), &event(2, 5, "lint: succeeded"));
        let value: Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(value["jsonrpc"], json!("2.0"));
        assert_eq!(value["method"], json!("notifications/progress"));
        assert_eq!(value["params"]["progressToken"], json!("verify-1"));
        assert_eq!(value["params"]["progress"], json!(2));
        assert_eq!(value["params"]["total"], json!(5));
        assert_eq!(value["params"]["message"], json!("lint: succeeded"));
    }

    #[tokio::test]
    async fn frames_arrive_in_emission_order_and_the_last_frame_is_kept() {
        let (factory, mut stream) = progress_stream();
        let last = stream.last_handle();
        let sink = factory(json!(7));
        sink(event(0, 2, "pending"));
        sink(event(1, 2, "a: started"));

        assert_eq!(
            stream.recv().await.unwrap(),
            progress_notification(&json!(7), &event(0, 2, "pending"))
        );
        assert_eq!(
            stream.recv().await.unwrap(),
            progress_notification(&json!(7), &event(1, 2, "a: started"))
        );
        let heartbeat = last.lock().unwrap().clone().unwrap();
        assert!(heartbeat.contains("\"progress\":1"), "{heartbeat}");
    }

    #[tokio::test]
    async fn a_full_queue_drops_instead_of_blocking() {
        let (factory, mut stream) = progress_stream();
        let sink = factory(json!("t"));
        for index in 0..(CHANNEL_CAPACITY * 3) {
            sink(event(index, CHANNEL_CAPACITY * 3, "x"));
        }
        let mut drained = 0;
        while stream.try_recv().is_some() {
            drained += 1;
        }
        assert_eq!(
            drained, CHANNEL_CAPACITY,
            "bounded, never more than capacity"
        );
    }

    #[tokio::test]
    async fn drain_returns_every_queued_frame_in_order() {
        let (factory, mut stream) = progress_stream();
        let sink = factory(json!(1));
        for index in 0..3 {
            sink(event(index, 3, "x"));
        }
        let frames = stream.drain();
        assert_eq!(frames.len(), 3);
        assert!(frames[0].contains("\"progress\":0"));
        assert!(frames[2].contains("\"progress\":2"));
        assert!(stream.drain().is_empty());
    }

    #[tokio::test]
    async fn dropping_every_sink_closes_the_stream() {
        let (factory, mut stream) = progress_stream();
        let sink = factory(json!(1));
        sink(event(0, 1, "pending"));
        drop(sink);
        drop(factory);
        assert!(stream.recv().await.is_some());
        assert!(stream.recv().await.is_none(), "producers gone");
    }
}
