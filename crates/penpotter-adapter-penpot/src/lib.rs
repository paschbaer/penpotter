//! penpotter-adapter-penpot — the Penpot REST API (v2.17) adapter.
//!
//! A mapping layer plus one concrete transport: each tool name maps onto one
//! Penpot main-API RPC (`POST <base>/api/main/<rpc>` with a kebab-case body and
//! the `Authorization: Token <token>` header), and the response maps back onto
//! an MCP tool result. The socket is opened only by [`ReqwestTransport`]; the
//! [`PenpotHttp`] port keeps tests and the composition root free of it.
//!
//! ```no_run
//! use std::sync::Arc;
//! use penpotter_adapter_penpot::{PenpotDispatcher, PenpotHttp, ReqwestTransport};
//!
//! let http: Arc<dyn PenpotHttp> = Arc::new(ReqwestTransport::with_default_timeout().unwrap());
//! let dispatcher = PenpotDispatcher::from_env(http);
//! ```

pub mod config;
pub mod dispatcher;
pub mod reqwest_transport;
pub mod response;
pub mod rpc;
pub mod transport;

pub use config::{PenpotConfig, BASE_URL_ENV, DEFAULT_BASE_URL, TOKEN_ENV};
pub use dispatcher::PenpotDispatcher;
pub use reqwest_transport::{ReqwestTransport, DEFAULT_TIMEOUT};
pub use rpc::PenpotCommand;
pub use transport::{
    PenpotHttp, PenpotRequest, PenpotResponse, TransportError, UnavailableTransport,
};
