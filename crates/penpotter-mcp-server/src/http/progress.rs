//! SSE response framing for progress notifications. The streamable-HTTP
//! response upgrade lives here; the legacy transport frames its own stream.

use std::sync::Arc;
use std::time::Duration;

use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use super::{echo_session_id, HttpState};
use crate::wire;

pub(crate) fn accept_wants_sse(headers: &HeaderMap) -> bool {
    headers
        .get(axum::http::header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .map(|accept| {
            accept
                .split(',')
                .any(|part| part.trim().split(';').next() == Some("text/event-stream"))
        })
        .unwrap_or(false)
}

pub(crate) fn progress_token_present(msg: &Value) -> bool {
    // MCP's progressToken is string|number. An explicit `null` is NOT a token.
    matches!(
        msg.pointer("/params/_meta/progressToken"),
        Some(Value::String(_)) | Some(Value::Number(_))
    )
}

/// SSE response: progress frames plus keep-alive comment frames during the
/// (possibly long) dispatch, then the single JSON-RPC result frame.
pub(super) fn sse_response(state: &Arc<HttpState>, headers: &HeaderMap, msg: Value) -> Response {
    let (tx, rx) = mpsc::channel::<Result<Event, std::convert::Infallible>>(4);
    let dispatcher = state.dispatcher.clone();
    let tools = state.tools.clone();
    let heartbeat_ms = state.sse_keep_alive_ms.max(1);
    let request_id = msg.get("id").cloned().unwrap_or(Value::Null);
    tokio::spawn(async move {
        let (factory, mut progress) = crate::progress_stream::progress_stream();
        let last = progress.last_handle();
        let mut handle = tokio::task::spawn_blocking(move || {
            wire::handle_request_with_progress(&tools, &dispatcher, &msg, Some(factory))
        });
        let mut heartbeat = tokio::time::interval(Duration::from_millis(heartbeat_ms));
        heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        heartbeat.tick().await; // consume the immediate first tick
        let joined = loop {
            tokio::select! {
                joined = &mut handle => break joined,
                frame = progress.recv() => {
                    match frame {
                        Some(payload) => {
                            let _ = tx
                                .send(Ok(Event::default().event("message").data(payload)))
                                .await;
                        }
                        // Producers gone: wait only for the dispatch result.
                        None => break (&mut handle).await,
                    }
                }
                _ = heartbeat.tick() => {
                    // Drain FIRST so a repeat can never overtake an older
                    // queued frame (progress must stay non-decreasing).
                    let queued = progress.drain();
                    let drained = !queued.is_empty();
                    for payload in queued {
                        let _ = tx
                            .send(Ok(Event::default().event("message").data(payload)))
                            .await;
                    }
                    if drained {
                        continue;
                    }
                    let repeat = last.lock().ok().and_then(|slot| slot.clone());
                    if let Some(payload) = repeat {
                        let _ = tx
                            .send(Ok(Event::default().event("message").data(payload)))
                            .await;
                    }
                }
            }
        };
        // Dispatch finished: flush the queue, THEN the single response frame.
        for payload in progress.drain() {
            let _ = tx
                .send(Ok(Event::default().event("message").data(payload)))
                .await;
        }
        let response = match joined {
            Ok(Some(v)) => v,
            Ok(None) => Value::Null, // notification — nothing to stream
            Err(join_err) => json!({
                "jsonrpc": "2.0",
                "id": request_id,
                "error": { "code": -32603, "message": format!("internal error: {join_err}") },
            }),
        };
        if !response.is_null() {
            let _ = tx
                .send(Ok(Event::default()
                    .event("message")
                    .data(response.to_string())))
                .await;
        }
    });
    let resp = Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::new().interval(Duration::from_millis(heartbeat_ms)))
        .into_response();
    echo_session_id(headers, resp)
}
