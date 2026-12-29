//! Penpot connection settings, resolved from the environment.

use penpotter_core::{ErrorCode, PenpotterError};

/// Public Penpot origin used when no override is configured.
pub const DEFAULT_BASE_URL: &str = "https://design.penpot.app";
/// Environment variable overriding the Penpot origin.
pub const BASE_URL_ENV: &str = "PENPOTTER_PENPOT_BASE_URL";
/// Environment variable carrying the Penpot access token.
pub const TOKEN_ENV: &str = "PENPOTTER_PENPOT_TOKEN";
/// Environment variable overriding the RPC path prefix.
pub const PATH_PREFIX_ENV: &str = "PENPOTTER_PENPOT_PATH_PREFIX";
/// Default RPC path prefix (the canonical command route of the Penpot API).
pub const DEFAULT_PATH_PREFIX: &str = "/api/rpc/command/";
/// Legacy RPC path prefix: Penpot serves the same commands under
/// `/api/main/methods/<method-name>` (the route the official Penpot MCP
/// backend client uses). Both routes are wrapped by the same middleware.
pub const LEGACY_PATH_PREFIX: &str = "/api/main/methods/";

/// Normalizes a configured prefix to `<leading slash><...><trailing slash>`.
pub fn normalize_prefix(raw: Option<&str>) -> String {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_PATH_PREFIX.to_string();
    };
    let trimmed = value.trim_matches('/');
    if trimmed.is_empty() {
        return DEFAULT_PATH_PREFIX.to_string();
    }
    format!("/{trimmed}/")
}

/// Origin, RPC path prefix and access token for the Penpot API.
#[derive(Clone, PartialEq, Eq)]
pub struct PenpotConfig {
    base_url: String,
    path_prefix: String,
    token: String,
}

impl PenpotConfig {
    /// Builds a config with the default RPC path prefix, trimming a trailing
    /// slash from the origin.
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            path_prefix: DEFAULT_PATH_PREFIX.to_string(),
            token: token.into(),
        }
    }

    /// Replaces the RPC path prefix (normalized to a leading and trailing
    /// slash); a blank value restores the default.
    pub fn with_path_prefix(mut self, prefix: impl AsRef<str>) -> Self {
        self.path_prefix = normalize_prefix(Some(prefix.as_ref()));
        self
    }

    /// Resolves the settings through an injected lookup, so the resolution
    /// rules are testable without touching the process environment.
    ///
    /// - `PENPOTTER_PENPOT_BASE_URL`: optional; blank counts as absent.
    /// - `PENPOTTER_PENPOT_PATH_PREFIX`: optional; blank counts as absent.
    /// - `PENPOTTER_PENPOT_TOKEN`: required, non-blank and header-safe.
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
        let path_prefix = normalize_prefix(lookup(PATH_PREFIX_ENV).as_deref());
        Ok(Self::new(base_url, token).with_path_prefix(path_prefix))
    }

    /// Resolves the settings from the process environment.
    pub fn from_env() -> Result<Self, PenpotterError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn path_prefix(&self) -> &str {
        &self.path_prefix
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Full URL of one Penpot RPC command.
    pub fn endpoint(&self, rpc_name: &str) -> String {
        format!("{}{}{}", self.base_url, self.path_prefix, rpc_name)
    }
}

impl std::fmt::Debug for PenpotConfig {
    /// The token never appears in diagnostics.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PenpotConfig")
            .field("base_url", &self.base_url)
            .field("path_prefix", &self.path_prefix)
            .field("token", &"<redacted>")
            .finish()
    }
}
