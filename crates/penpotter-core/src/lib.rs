//! penpotter-core — bounded context "Server Core Ports": the port surface the
//! protocol layer depends on (DIP). No transport, no HTTP, no filesystem.

pub mod error;
pub mod progress;
pub mod tool;

pub use error::{ErrorCode, PenpotterError};
pub use progress::{ProgressEvent, ProgressSink, ProgressSinkFactory};
pub use tool::{ToolCatalog, ToolDispatcher};
