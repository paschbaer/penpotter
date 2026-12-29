//! Shared in-process HTTP harness for the transport tests (no network, no
//! fixture workspace).

#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use penpotter_core::ToolDispatcher;
use penpotter_mcp_server::http::guard::HostGuard;
use penpotter_mcp_server::http::{router, HttpState};
use penpotter_mcp_server::registration;
use penpotter_mcp_server::sse::audit::StderrAudit;
use penpotter_mcp_server::sse::dispatch::WireDispatch;
use penpotter_mcp_server::sse::session::Limits;
use penpotter_mcp_server::sse::SseState;
use penpotter_mcp_server::stub::StubDispatcher;
use tower::ServiceExt;

/// A router with the stub dispatcher and the embedded catalog.
pub fn app_with(auth_token: Option<&str>, sse_max_sessions: usize) -> Router {
    let dispatcher: Arc<dyn ToolDispatcher> = Arc::new(StubDispatcher::new("http"));
    let tools = registration::embedded().tools_list_value();
    let limits = Limits::new(
        sse_max_sessions,
        Duration::from_millis(50),
        Duration::from_millis(500),
    )
    .expect("valid limits");
    let sse = Arc::new(SseState::new(
        limits,
        Arc::new(StderrAudit),
        Arc::new(WireDispatch::new(Arc::clone(&dispatcher), tools.clone())),
        50,
        auth_token.map(|t| t.to_string()),
    ));
    let state = Arc::new(HttpState {
        dispatcher,
        sse,
        tools,
        auth_token: auth_token.map(|t| t.to_string()),
        sse_keep_alive_ms: 50,
        port: 3003,
        bind_host: "127.0.0.1".to_string(),
        guard: Arc::new(HostGuard::default_guard()),
    });
    router(state)
}

pub struct Reply {
    pub status: StatusCode,
    pub body: String,
    pub content_type: Option<String>,
    pub session_id: Option<String>,
}

/// Sends one request through the router and reads the whole body. A request
/// without a `Host` header gets `127.0.0.1:3003`, so the Host/Origin guard
/// accepts it; a test that wants another Host sets its own header.
pub async fn send(app: Router, mut req: Request<Body>) -> Reply {
    if req.headers().get("host").is_none() {
        req.headers_mut()
            .insert("host", "127.0.0.1:3003".parse().expect("host value"));
    }
    let resp = app.oneshot(req).await.expect("router answers");
    let status = resp.status();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let session_id = resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let bytes = resp.into_body().collect().await.expect("body read").to_bytes();
    Reply {
        status,
        body: String::from_utf8_lossy(&bytes).to_string(),
        content_type,
        session_id,
    }
}

/// Builds a POST /mcp request with the given headers and body.
pub fn post_mcp(headers: &[(&str, &str)], body: &str) -> Request<Body> {
    let mut builder = Request::builder().method("POST").uri("/mcp");
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}
