//! penpotter-adapter-penpot — the Penpot REST API (v2.17) adapter.
//!
//! A mapping layer plus one concrete transport: each tool name maps onto one
//! Penpot main-API RPC (`POST <base>/api/rpc/command/<rpc>` with a kebab-case body and
//! the `Authorization: Token <token>` header), and the response maps back onto
//! an MCP tool result. The socket is opened only by [`ReqwestTransport`]; the
//! [`PenpotHttp`] port keeps tests and the composition root free of it.
//!
//! [`files`] and [`spike`] add the file-level change protocol (`get-file` →
//! `update-file` with `mod-obj` changes) that lets the server edit designs
//! without a browser.
//!
//! ```no_run
//! use std::sync::Arc;
//! use penpotter_adapter_penpot::{PenpotDispatcher, PenpotHttp, ReqwestTransport};
//!
//! let http: Arc<dyn PenpotHttp> = Arc::new(ReqwestTransport::with_default_timeout().unwrap());
//! let dispatcher = PenpotDispatcher::from_env(http);
//! ```
mod body;

pub mod args;
pub mod attrs;
pub mod change;
pub mod changes;
pub mod config;
pub mod content;
pub mod detail;
pub mod diagnostics;
pub mod dispatcher;
pub mod edit;
pub mod files;
pub mod geometry;
pub mod history;
pub mod json_eq;
pub mod library;
pub mod media;
pub mod objects;
pub mod pages;
pub mod place;
pub mod probes;
pub mod properties;
pub mod registry;
pub mod reqwest_transport;
pub mod response;
pub mod rpc;
pub mod shape_types;
pub mod shapes;
pub mod snapshot;
pub mod spike;
pub mod structure;
pub mod text;
pub mod transit;
pub mod transport;

pub use args::NAME_MAX_CHARS;
pub use config::{
    normalize_prefix, PenpotConfig, BASE_URL_ENV, DEFAULT_BASE_URL, DEFAULT_PATH_PREFIX,
    LEGACY_PATH_PREFIX, PATH_PREFIX_ENV, TOKEN_ENV,
};
pub use dispatcher::PenpotDispatcher;
pub use files::{FileRevision, PageSummary, ShapeRef};
pub use reqwest_transport::{
    resolve_timeout, timeout_from_env, timeout_from_lookup, ReqwestTransport, DEFAULT_TIMEOUT,
    MAX_RESPONSE_BYTES, MAX_TIMEOUT, MIN_TIMEOUT, TIMEOUT_ENV,
};
pub use rpc::PenpotCommand;
pub use transport::{
    BodyEncoding,
    PenpotHttp, PenpotRequest, PenpotResponse, RawRequest, TransportError, UnavailableTransport,
};
