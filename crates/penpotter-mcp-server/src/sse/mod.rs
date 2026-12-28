//! Legacy HTTP+SSE transport (specs/009-legacy-sse-transport).
//!
//! Additive transport alongside the streamable-HTTP endpoint: `GET /sse` opens
//! a session stream and `POST /messages` acknowledges JSON-RPC messages whose
//! answers arrive on that stream. The state below is independent of
//! [`crate::http::HttpState`], so the handlers never depend on the HTTP *state*;
//! they do share the transport-neutral auth/media/progress primitives that live
//! in `crate::http`.

pub mod audit;
pub mod dispatch;
pub mod handlers;
pub mod registry;
pub mod session;

use std::sync::Arc;

use axum::routing::{get, post};
use axum::Router;

use audit::TransportAudit;
use dispatch::MessageDispatch;
use registry::SessionRegistry;
use session::Limits;

/// Everything the legacy handlers need: the session aggregate, the audit and
/// dispatch ports, and the transport knobs.
pub struct SseState {
    pub registry: Arc<SessionRegistry>,
    pub audit: Arc<dyn TransportAudit>,
    pub dispatch: Arc<dyn MessageDispatch>,
    pub limits: Limits,
    pub sse_keep_alive_ms: u64,
    pub auth_token: Option<String>,
}

impl SseState {
    pub fn new(
        limits: Limits,
        audit: Arc<dyn TransportAudit>,
        dispatch: Arc<dyn MessageDispatch>,
        sse_keep_alive_ms: u64,
        auth_token: Option<String>,
    ) -> Self {
        let registry = Arc::new(SessionRegistry::new(limits, Arc::clone(&audit)));
        Self {
            registry,
            audit,
            dispatch,
            limits,
            sse_keep_alive_ms: sse_keep_alive_ms.max(1),
            auth_token,
        }
    }
}

/// Router with the legacy endpoints; merged into the main HTTP router.
pub fn router(state: Arc<SseState>) -> Router {
    Router::new()
        .route("/sse", get(handlers::open_stream))
        .route("/messages", post(handlers::post_message))
        .with_state(state)
}

