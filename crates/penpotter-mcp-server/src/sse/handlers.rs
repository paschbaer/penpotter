//! Legacy HTTP+SSE handlers (specs/009-legacy-sse-transport, T011).
//!
//! `GET /sse` opens the session stream and announces the message endpoint;
//! `POST /messages` acknowledges JSON-RPC messages and delivers their answers on
//! that stream. Both handlers are protocol-only: dispatch sits behind
//! `MessageDispatch`, session state behind `SessionRegistry`.

use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{RawQuery, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::Stream;

use crate::http::{auth, media, progress};
use crate::progress_stream;
use crate::sse::registry::CreateError;
use crate::sse::session::{OutboundFrame, RejectionReason, SessionState, TransportSessionId};
use crate::sse::SseState;

/// `GET /sse`: opens a session and streams `endpoint` then `message` events.
pub async fn open_stream(State(state): State<Arc<SseState>>, headers: HeaderMap) -> Response {
    if !auth::authorized(state.auth_token.as_deref(), &headers) {
        state.registry.record_rejection(RejectionReason::Auth);
        return auth::unauthorized();
    }
    if !progress::accept_wants_sse(&headers) {
        state
            .registry
            .record_rejection(RejectionReason::NotAcceptable);
        return error(StatusCode::NOT_ACCEPTABLE, "not_acceptable");
    }
    let created = match state.registry.create(Instant::now()) {
        Ok(created) => created,
        Err(CreateError::CapacityReached) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "error": "session_capacity_reached",
                    "maxSessions": state.limits.max_sessions(),
                })),
            )
                .into_response();
        }
        Err(CreateError::EntropyUnavailable) => {
            return error(StatusCode::INTERNAL_SERVER_ERROR, "entropy_unavailable");
        }
    };

    let session_id = created.session.id().clone();
    let endpoint = format!("/messages?sessionId={}", session_id.as_str());
    let heartbeat_ms = state.sse_keep_alive_ms.max(1);
    let (tx, rx) = mpsc::channel::<Result<Event, std::convert::Infallible>>(4);

    let mut frames = created.frames;
    let mut shutdown = created.shutdown;
    tokio::spawn(async move {
        if tx
            .send(Ok(Event::default().event("endpoint").data(endpoint)))
            .await
            .is_err()
        {
            return;
        }
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                frame = frames.recv() => {
                    match frame {
                        Some(OutboundFrame::Progress(payload))
                        | Some(OutboundFrame::Response(payload)) => {
                            if tx
                                .send(Ok(Event::default().event("message").data(payload)))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    let body = GuardedStream {
        inner: ReceiverStream::new(rx),
        registry: Arc::clone(&state.registry),
        id: session_id,
    };
    let mut response = Sse::new(body)
        .keep_alive(
            KeepAlive::new()
                .text("keep-alive")
                .interval(Duration::from_millis(heartbeat_ms)),
        )
        .into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
        .headers_mut()
        .insert("x-accel-buffering", HeaderValue::from_static("no"));
    response
}

/// Body wrapper: when the client disconnects (body dropped), the session ends.
struct GuardedStream {
    inner: ReceiverStream<Result<Event, std::convert::Infallible>>,
    registry: Arc<crate::sse::registry::SessionRegistry>,
    id: TransportSessionId,
}

impl Stream for GuardedStream {
    type Item = Result<Event, std::convert::Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

impl Drop for GuardedStream {
    fn drop(&mut self) {
        // Client disconnect: end the session and audit the reason (idempotent).
        self.registry
            .remove(&self.id, RejectionReason::ClientDisconnect);
    }
}

/// `POST /messages?sessionId=…`: acknowledges one JSON-RPC message.
pub async fn post_message(
    State(state): State<Arc<SseState>>,
    headers: HeaderMap,
    query: RawQuery,
    body: Bytes,
) -> Response {
    if !auth::authorized(state.auth_token.as_deref(), &headers) {
        state.registry.record_rejection(RejectionReason::Auth);
        return auth::unauthorized();
    }
    if !media::is_json_content_type(
        headers
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
    ) {
        state
            .registry
            .record_rejection(RejectionReason::UnsupportedMedia);
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    let Some(id) = session_id_from_query(query.0.as_deref()) else {
        state
            .registry
            .record_rejection(RejectionReason::UnknownSession);
        return error(StatusCode::NOT_FOUND, "unknown_session");
    };
    let Some(session) = state.registry.lookup(&id) else {
        state
            .registry
            .record_rejection(RejectionReason::UnknownSession);
        return error(StatusCode::NOT_FOUND, "unknown_session");
    };
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        state
            .registry
            .record_rejection(RejectionReason::MalformedBody);
        return error(StatusCode::BAD_REQUEST, "parse_error");
    };
    if msg.is_array() || !msg.is_object() || msg["method"].as_str().is_none() {
        state
            .registry
            .record_rejection(RejectionReason::MalformedBody);
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let now = Instant::now();
    if session.is_expired_at(now) {
        let reason = if now >= session.expires_at() {
            RejectionReason::MaxLifetime
        } else {
            RejectionReason::IdleTimeout
        };
        state.registry.remove(session.id(), reason);
        state
            .registry
            .record_rejection(RejectionReason::UnknownSession);
        return error(StatusCode::NOT_FOUND, "unknown_session");
    }
    session.touch(now);

    // FR-004: notifications are acknowledged without a frame.
    if crate::wire::is_notification(&msg) {
        return StatusCode::ACCEPTED.into_response();
    }

    // FR-018: a session must initialize before other requests.
    let method = msg["method"].as_str().unwrap_or("").to_string();
    if session.state() == SessionState::AwaitingInitialize && method != "initialize" {
        let request_id = msg.get("id").cloned().unwrap_or(Value::Null);
        let frame = json!({
            "jsonrpc": "2.0",
            "id": request_id,
            "error": { "code": -32002, "message": "Server not initialized" },
        });
        if session
            .outbound()
            .try_send(OutboundFrame::Response(frame.to_string()))
            .is_err()
        {
            state
                .registry
                .remove(session.id(), RejectionReason::DeliveryFailed);
        }
        return StatusCode::ACCEPTED.into_response();
    }

    let is_initialize = method == "initialize";
    let request_id = msg.get("id").cloned().unwrap_or(Value::Null);
    let has_token = progress::progress_token_present(&msg);

    let dispatch = Arc::clone(&state.dispatch);
    let registry = Arc::clone(&state.registry);
    let session = Arc::clone(&session);
    tokio::spawn(async move {
        let (factory, mut progress) = progress_stream::progress_stream();
        let sink = if has_token { Some(factory) } else { None };
        let mut handle = tokio::task::spawn_blocking(move || dispatch.dispatch(&msg, sink));

        let sender = session.outbound();
        let joined = loop {
            tokio::select! {
                joined = &mut handle => break joined,
                frame = progress.recv() => {
                    match frame {
                        Some(payload) => {
                            // Best-effort: a full queue drops progress frames.
                            let _ = sender.try_send(OutboundFrame::Progress(payload));
                        }
                        // Producers gone: only the dispatch result can still arrive.
                        None => break (&mut handle).await,
                    }
                }
            }
        };

        let response = match joined {
            Ok(Some(value)) => value,
            Ok(None) => Value::Null, // notification — nothing to deliver
            Err(join_error) => json!({
                "jsonrpc": "2.0",
                "id": request_id,
                "error": { "code": -32603, "message": format!("internal error: {join_error}") },
            }),
        };

        // Flush queued progress BEFORE the response (FR-022, same as /mcp).
        for payload in progress.drain() {
            let _ = sender.try_send(OutboundFrame::Progress(payload));
        }

        if is_initialize && response.get("result").is_some() {
            session.mark_initialized();
        }
        if !response.is_null()
            && session
                .outbound()
                .try_send(OutboundFrame::Response(response.to_string()))
                .is_err()
        {
            // FR-011: a response that cannot be delivered ends the session.
            registry.remove(session.id(), RejectionReason::DeliveryFailed);
        }
    });

    StatusCode::ACCEPTED.into_response()
}

fn session_id_from_query(query: Option<&str>) -> Option<TransportSessionId> {
    query?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "sessionId")
        .and_then(|(_, value)| TransportSessionId::from_hex(value))
}

fn error(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}


