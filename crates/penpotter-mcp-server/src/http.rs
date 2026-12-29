//! Streamable-HTTP transport: axum router with a hand-rolled MCP wire over the
//! shared dispatch, a health endpoint and stable error frames:
//! - POST /mcp: JSON-RPC; batch arrays rejected with 400/-32600; undecodable
//!   JSON answered with 400/-32700 parse-error frames; notifications answered
//!   with 202 silence.
//! - SSE responses when the request carries `text/event-stream` Accept AND a
//!   `_meta.progressToken`, `event: message` / `data:` framing with keep-alive
//!   comment frames during silence.
//! - GET/DELETE /mcp: 405/-32000 "method not allowed (stateless mode)".
//! - `mcp-session-id`: accepted and echoed (never minted — stateless mode).
//! - Bearer auth when PENPOTTER_AUTH_TOKEN is set (timing-safe digest compare).

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use crate::startup::{self, StartupConfig};
use crate::wire;

pub(crate) mod auth;
pub mod guard;
pub(crate) mod media;
pub(crate) mod progress;

pub struct HttpState {
    pub dispatcher: Arc<dyn ToolDispatcher>,
    /// Composed legacy HTTP+SSE transport: additive endpoints on the same
    /// listener, independent of the streamable-HTTP state above.
    pub sse: Arc<crate::sse::SseState>,
    /// tools/list projection (name, description, inputSchema).
    pub tools: Value,
    pub auth_token: Option<String>,
    pub sse_keep_alive_ms: u64,
    pub port: u16,
    pub bind_host: String,
    /// Host/Origin allowlist guarding every route.
    pub guard: Arc<guard::HostGuard>,
}

fn rpc_error_frame(code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": { "code": code, "message": message },
    })
}

/// Echoes an inbound mcp-session-id header (never mints one — stateless).
fn echo_session_id(headers: &HeaderMap, mut resp: Response) -> Response {
    if let Some(sid) = headers.get("mcp-session-id") {
        if let Ok(v) = HeaderValue::from_bytes(sid.as_bytes()) {
            resp.headers_mut().insert("mcp-session-id", v);
        }
    }
    resp
}

async fn health() -> Response {
    Json(startup::health_payload()).into_response()
}

async fn mcp_not_allowed(State(state): State<Arc<HttpState>>, headers: HeaderMap) -> Response {
    if !auth::authorized(state.auth_token.as_deref(), &headers) {
        return auth::unauthorized();
    }
    let resp = (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(rpc_error_frame(
            -32000,
            "method not allowed (stateless mode)",
        )),
    )
        .into_response();
    echo_session_id(&headers, resp)
}

async fn mcp_post(
    State(state): State<Arc<HttpState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !auth::authorized(state.auth_token.as_deref(), &headers) {
        return auth::unauthorized();
    }
    // The Accept/Content-Type gates run BEFORE any body parsing —
    // 406/-32000 (Accept) or 415/-32000 (Content-Type).
    if let Err((status, message)) = media::validate_request_media(&headers) {
        let resp = (status, Json(rpc_error_frame(-32000, message))).into_response();
        return echo_session_id(&headers, resp);
    }
    // Undecodable JSON gets a JSON-RPC -32700 frame (id null), 400.
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        let resp = (StatusCode::BAD_REQUEST, Json(wire::parse_error_frame())).into_response();
        return echo_session_id(&headers, resp);
    };
    // Batch/array bodies bypass per-request pre-checks — reject.
    if msg.is_array() {
        let resp = (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "jsonrpc": "2.0",
                "error": { "code": -32600, "message": "batch requests are not supported" },
                "id": null,
            })),
        )
            .into_response();
        return echo_session_id(&headers, resp);
    }
    if !msg.is_object() || msg["method"].as_str().is_none() {
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let resp = (StatusCode::BAD_REQUEST, Json(wire::invalid_request_frame(id)))
            .into_response();
        return echo_session_id(&headers, resp);
    }
    // Foreign notifications are NEVER answered — 202 Accepted, empty.
    if wire::is_notification(&msg) {
        return echo_session_id(&headers, StatusCode::ACCEPTED.into_response());
    }

    let wants_sse = progress::accept_wants_sse(&headers) && progress::progress_token_present(&msg);
    if wants_sse {
        return progress::sse_response(&state, &headers, msg);
    }

    let dispatcher = state.dispatcher.clone();
    let tools = state.tools.clone();
    let req_id = msg["id"].clone();
    let response =
        tokio::task::spawn_blocking(move || wire::handle_request(&tools, &dispatcher, &msg))
            .await
            .unwrap_or_else(|join_err| {
                // No-panic request path: a panicking dispatch degrades to -32603.
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": { "code": -32603, "message": format!("internal error: {join_err}") },
                }))
            });
    let Some(response) = response else {
        return echo_session_id(&headers, StatusCode::ACCEPTED.into_response());
    };
    let resp = Json(response).into_response();
    echo_session_id(&headers, resp)
}

pub fn router(state: Arc<HttpState>) -> Router {
    let sse = Arc::clone(&state.sse);
    let guard = Arc::clone(&state.guard);
    Router::new()
        .route("/health", get(health))
        .route(
            "/mcp",
            post(mcp_post).get(mcp_not_allowed).delete(mcp_not_allowed),
        )
        .with_state(state)
        .merge(crate::sse::router(sse))
        .layer(axum::middleware::from_fn(
            move |request: axum::extract::Request, next: axum::middleware::Next| {
                let guard = Arc::clone(&guard);
                async move { guard::guard_requests(guard, request, next).await }
            },
        ))
}

/// Binds `host:port` (loopback-constrained by StartupConfig) and serves the
/// router until Ctrl-C (SIGINT) or — on unix — SIGTERM. Emits the pinned ready
/// line.
pub async fn serve(cfg: &StartupConfig, state: Arc<HttpState>) -> Result<(), String> {
    let addr = resolve_addr(&cfg.bind_host, cfg.port)?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {addr} failed: {e}"))?;
    {
        let mut stderr = std::io::stderr();
        let _ = writeln!(stderr, "{}", cfg.ready_line());
    }
    let close_state = Arc::clone(&state);
    let (sweep_stop, sweep_stop_rx) = tokio::sync::watch::channel(false);
    let sweeper = tokio::spawn(sweep_loop(
        Arc::clone(&state.sse.registry),
        sweep_tick(&state),
        sweep_stop_rx,
    ));
    let served = axum::serve(listener, router(state))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            // End every stream BEFORE the drain waits for connections — an
            // open SSE stream would otherwise never end.
            close_state
                .sse
                .registry
                .close_all(crate::sse::session::RejectionReason::Shutdown);
        })
        .await;
    let _ = sweep_stop.send(true);
    let _ = sweeper.await;
    served.map_err(|e| format!("server error: {e}"))
}

/// Sweep cadence: at most 30 s, at most the idle window, never below 100 ms.
fn sweep_tick(state: &HttpState) -> Duration {
    sweep_tick_for(state.sse.limits.idle())
}

fn sweep_tick_for(idle: Duration) -> Duration {
    idle.min(Duration::from_secs(30))
        .max(Duration::from_millis(100))
}

/// Background expiry loop for legacy sessions; stops on shutdown.
async fn sweep_loop(
    registry: Arc<crate::sse::registry::SessionRegistry>,
    tick: Duration,
    mut stop: tokio::sync::watch::Receiver<bool>,
) {
    let mut ticker = tokio::time::interval(tick);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ticker.tick().await; // consume the immediate first tick
    loop {
        tokio::select! {
            changed = stop.changed() => {
                if changed.is_err() || *stop.borrow() {
                    break;
                }
            }
            _ = ticker.tick() => {
                registry.sweep_at(std::time::Instant::now());
            }
        }
    }
}

/// Graceful-shutdown trigger, unix: Ctrl-C (SIGINT) OR SIGTERM.
#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{signal, SignalKind};
    let mut terminate = match signal(SignalKind::terminate()) {
        Ok(signal) => signal,
        Err(_) => return wait_ctrl_c().await,
    };
    tokio::select! {
        _ = wait_ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}

/// Graceful-shutdown trigger, non-unix: Ctrl-C (SIGINT) only.
#[cfg(not(unix))]
async fn shutdown_signal() {
    wait_ctrl_c().await;
}

async fn wait_ctrl_c() {
    let _ = tokio::signal::ctrl_c().await;
}

fn resolve_addr(host: &str, port: u16) -> Result<std::net::SocketAddr, String> {
    use std::net::{IpAddr, SocketAddr};
    let ip: IpAddr = match host {
        "localhost" => IpAddr::from([127, 0, 0, 1]),
        other => other
            .parse()
            .map_err(|_| format!("invalid bind host: {other}"))?,
    };
    Ok(SocketAddr::new(ip, port))
}
