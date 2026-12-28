//! penpotter-mcp-server — MCP protocol layer: frozen-catalog tool registration,
//! env-contract startup and the transports (stdio + axum streamable HTTP plus
//! the legacy HTTP+SSE transport). Tool semantics live behind the
//! [`penpotter_core::ToolDispatcher`] port; the composition root (`main.rs`)
//! wires the concrete dispatcher.

pub mod http;
pub mod progress_stream;
pub mod registration;
pub mod routing;
pub mod sse;
pub mod startup;
pub mod stdio;
pub mod stub;
pub mod wire;

pub use registration::{CATALOG_JSON, ToolRegistry};
