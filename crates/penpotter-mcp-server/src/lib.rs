//! penpotter-mcp-server - MCP protocol layer and transports.
//!
//! Planned module split (see memory-bank/systemPatterns.md):
//! - `wire` - shared JSON-RPC dispatch (initialize, ping, tools/list, tools/call)
//! - transports - stdio and streamable HTTP
//! - `registration` - tool catalog surface
//! - `startup` - environment contract
//!
//! Business logic stays behind domain ports in a separate crate; this crate
//! only maps protocol.
