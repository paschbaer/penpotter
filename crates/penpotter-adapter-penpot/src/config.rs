//! Penpot connection settings, resolved from the environment.

use penpotter_core::{ErrorCode, PenpotterError};

/// Public Penpot origin used when no override is configured.
pub const DEFAULT_BASE_URL: &str = "https://design.penpot.app";
/// Environment variable overriding the Penpot origin.
pub const BASE_URL_ENV: &str = "PENPOTTER_PENPOT_BASE_URL";
/// Environment variable carrying the Penpot access token.
pub const TOKEN_ENV: &str = "PENPOTTER_PENPOT_TOKEN";

/// Origin plus access token for the Penpot REST API.
#[derive(Clone, PartialEq, Eq)]
pub struct PenpotConfig {
    base_url: String,
    token: String,
}

impl PenpotConfig {
    /// Builds a config, trimming a trailing slash from the origin.
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        Self {
            base_url,
            token: token.into(),
        }
    }

    /// Resolves the settings through an injected lookup, so the resolution
    /// rules are testable without touching the process environment.
    ///
    /// - `PENPOTTER_PENPOT_BASE_URL`: optional; blank counts as absent.
    /// - `PENPOTTER_PENPOT_TOKEN`: required and non-blank.
    pub fn from_lookup<F>(lookup: F) -> Result<Self, PenpotterError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let base_url = lookup(BASE_URL_ENV)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let token = lookup(TOKEN_ENV).unwrap_or_default();
        if token.trim().is_empty() {
            return Err(PenpotterError::new(
                ErrorCode::ConfigurationMissing,
                format!(
                    "{TOKEN_ENV} is not set; the Penpot REST API requires an access token \
                     (sent as the Authorization: Token header)"
                ),
                false,
            ));
        }
        if !token.chars().all(|c| c.is_ascii_graphic()) {
            return Err(PenpotterError::new(
                ErrorCode::ConfigurationInvalid,
                format!(
                    "{TOKEN_ENV} contains characters that cannot be sent in an \
                     Authorization header"
                ),
                false,
            ));
        }
        Ok(Self::new(base_url, token))
    }

    /// Resolves the settings from the process environment.
    pub fn from_env() -> Result<Self, PenpotterError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Full URL of one main-API RPC.
    pub fn endpoint(&self, rpc_name: &str) -> String {
        format!("{}/api/main/{}", self.base_url, rpc_name)
    }
}

impl std::fmt::Debug for PenpotConfig {
    /// The token never appears in diagnostics.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PenpotConfig")
            .field("base_url", &self.base_url)
            .field("token", &"<redacted>")
            .finish()
    }
}
