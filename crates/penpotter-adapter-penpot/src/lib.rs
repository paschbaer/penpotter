//! penpotter-adapter-penpot — the Penpot REST API (v2.17) adapter.
//!
//! A pure mapping layer: each tool name maps onto one Penpot main-API RPC
//! (`POST <base>/api/main/<rpc>` with a kebab-case body and the
//! `Authorization: Token <token>` header), and the response maps back onto an
//! MCP tool result. The concrete HTTP client sits behind the [`PenpotHttp`]
//! port and is wired at the composition root; nothing here opens a socket.

pub mod config;
pub mod dispatcher;
pub mod response;
pub mod rpc;
pub mod transport;

pub use config::{PenpotConfig, BASE_URL_ENV, DEFAULT_BASE_URL, TOKEN_ENV};
pub use dispatcher::PenpotDispatcher;
pub use rpc::PenpotCommand;
pub use transport::{
    PenpotHttp, PenpotRequest, PenpotResponse, TransportError, UnavailableTransport,
};
