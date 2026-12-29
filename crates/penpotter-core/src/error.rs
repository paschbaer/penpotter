//! penpotter error contract: one typed error with a stable contract code that
//! projects into an MCP tool-result frame (`isError: true`).

use serde_json::{json, Value};

/// Stable contract codes. The string form is the wire-facing identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    CatalogInvalid,
    CatalogNotFound,
    ConfigurationMissing,
    ConfigurationInvalid,
    ToolNotFound,
    InvalidArguments,
    TransportUnavailable,
    UpstreamUnauthorized,
    UpstreamFailed,
    UpstreamProtocol,
    Internal,
}

impl ErrorCode {
    /// The contract-level identifier exposed on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::CatalogInvalid => "contract.catalog_invalid",
            ErrorCode::CatalogNotFound => "contract.catalog_not_found",
            ErrorCode::ConfigurationMissing => "contract.configuration_missing",
            ErrorCode::ConfigurationInvalid => "contract.configuration_invalid",
            ErrorCode::ToolNotFound => "contract.unsupported_function",
            ErrorCode::InvalidArguments => "contract.invalid_arguments",
            ErrorCode::TransportUnavailable => "upstream.transport_unavailable",
            ErrorCode::UpstreamUnauthorized => "upstream.unauthorized",
            ErrorCode::UpstreamFailed => "upstream.error",
            ErrorCode::UpstreamProtocol => "upstream.protocol",
            ErrorCode::Internal => "internal.error",
        }
    }
}

/// The single error type crossing the port boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenpotterError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
}

impl PenpotterError {
    pub fn new(code: ErrorCode, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            message: message.into(),
            retryable,
        }
    }

    /// The contract-level identifier of this error.
    pub fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    /// The agent-facing text: contract code, message and — when the caller may
    /// repeat the call — a `retryable` marker the model can act on.
    pub fn text(&self) -> String {
        let marker = if self.retryable { " (retryable)" } else { "" };
        format!("{}: {}{}", self.code_str(), self.message, marker)
    }

    /// Projects the error into an MCP tool-result frame.
    pub fn to_tool_result(&self) -> Value {
        json!({
            "content": [{
                "type": "text",
                "text": self.text(),
            }],
            "isError": true,
        })
    }
}

impl std::fmt::Display for PenpotterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl std::error::Error for PenpotterError {}
