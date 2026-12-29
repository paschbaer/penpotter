//! Host/Origin allowlist for the HTTP endpoints — DNS-rebinding and
//! foreign-page protection, mirroring the official penpot-mcp `RequestGuard`.
//!
//! Any web page the user opens can send requests to servers on the user's
//! machine. The `Host` check stops DNS rebinding, where a page on a foreign
//! domain whose name resolves to the loopback address reaches the server as a
//! same-origin request. The `Origin` check stops pages on foreign sites from
//! calling the endpoints directly. Both headers are compared by hostname only
//! (the port is ignored); a request without an `Origin` header comes from a
//! non-browser client and passes the `Origin` check.
//!
//! The allowlist comes from `PENPOTTER_ALLOWED_HOSTS`: comma-separated
//! hostnames without scheme or port, IPv6 in brackets (`[::1]`); `*` allows
//! any hostname. When unset, only loopback hostnames are allowed.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Environment variable holding the allowlist of hostnames.
pub const ALLOWED_HOSTS_ENV: &str = "PENPOTTER_ALLOWED_HOSTS";
/// Hostnames allowed when the variable is unset (every loopback form).
pub const DEFAULT_ALLOWED_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// Allowlist of hostnames accepted in the `Host` and `Origin` headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostGuard {
    /// `None` allows any hostname (`*`).
    allowed: Option<Vec<String>>,
}

impl HostGuard {
    /// Allows exactly the given hostnames (lowercase, without port).
    pub fn allowing(hostnames: &[&str]) -> Self {
        Self {
            allowed: Some(
                hostnames
                    .iter()
                    .map(|name| name.trim().to_ascii_lowercase())
                    .filter(|name| !name.is_empty())
                    .collect(),
            ),
        }
    }

    /// Allows every hostname (`*`).
    pub fn allowing_any() -> Self {
        Self { allowed: None }
    }

    /// The default allowlist: loopback hostnames only.
    pub fn default_guard() -> Self {
        Self::allowing(&DEFAULT_ALLOWED_HOSTS)
    }

    /// Resolves the allowlist through an injected lookup (testable).
    pub fn from_lookup<F>(lookup: F) -> Result<Self, String>
    where
        F: Fn(&str) -> Option<String>,
    {
        Self::parse(lookup(ALLOWED_HOSTS_ENV).as_deref().unwrap_or(""))
    }

    /// Resolves the allowlist from the process environment.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Parses the comma-separated allowlist; an empty value selects the
    /// default. An entry that is neither `*` nor a hostname is an error.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let entries: Vec<String> = raw
            .split(',')
            .map(|entry| entry.trim().to_ascii_lowercase())
            .filter(|entry| !entry.is_empty())
            .collect();
        for entry in &entries {
            if entry != "*" && !is_hostname(entry) {
                return Err(format!(
                    "{ALLOWED_HOSTS_ENV} entry \"{entry}\" is not a hostname; \
                     give hostnames without scheme, port or path (e.g. localhost, [::1])"
                ));
            }
        }
        if entries.is_empty() {
            return Ok(Self::default_guard());
        }
        if entries.iter().any(|entry| entry == "*") {
            return Ok(Self::allowing_any());
        }
        Ok(Self {
            allowed: Some(entries),
        })
    }

    /// Checks the `Host` and `Origin` header values of one request.
    pub fn check(&self, host: Option<&str>, origin: Option<&str>) -> Result<(), String> {
        let Some(allowed) = &self.allowed else {
            return Ok(());
        };
        let host = host
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "missing Host header".to_string())?;
        let hostname =
            hostname_of_host(host).ok_or_else(|| format!("unreadable Host header {host:?}"))?;
        if !allowed.contains(&hostname) {
            return Err(format!("host {hostname} is not allowed"));
        }
        if let Some(origin) = origin.map(str::trim).filter(|value| !value.is_empty()) {
            let name = hostname_of_origin(origin)
                .ok_or_else(|| format!("unreadable Origin header {origin:?}"))?;
            if !allowed.contains(&name) {
                return Err(format!("origin {name} is not allowed"));
            }
        }
        Ok(())
    }
}

/// The hostname of a `Host` header value: the bracketed IPv6 literal or the
/// name before the port, lowercased.
fn hostname_of_host(host: &str) -> Option<String> {
    let host = host.trim();
    if host.is_empty() {
        return None;
    }
    if host.starts_with('[') {
        let end = host.find(']')?;
        return Some(host[..=end].to_ascii_lowercase());
    }
    let name = host.split(':').next().unwrap_or(host).trim();
    (!name.is_empty()).then(|| name.to_ascii_lowercase())
}

/// The hostname of an `Origin` header value (`http(s)://host[:port]`).
fn hostname_of_origin(origin: &str) -> Option<String> {
    let origin = origin.trim();
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))?;
    let authority = rest.split('/').next().unwrap_or(rest);
    hostname_of_host(authority)
}

/// A valid allowlist entry: a hostname or a bracketed IPv6 address.
fn is_hostname(entry: &str) -> bool {
    if let Some(inner) = entry.strip_prefix('[').and_then(|e| e.strip_suffix(']')) {
        return !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.');
    }
    !entry.is_empty()
        && entry.split('.').all(|label| {
            !label.is_empty()
                && label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// One request header as a string, if present and readable.
fn header_value(request: &Request, name: header::HeaderName) -> Option<String> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}

/// Axum middleware: rejects a request whose `Host` or `Origin` hostname is not
/// on the allowlist with 403 and a JSON-RPC error frame.
pub async fn guard_requests(guard: Arc<HostGuard>, request: Request, next: Next) -> Response {
    let verdict = guard.check(
        header_value(&request, header::HOST).as_deref(),
        header_value(&request, header::ORIGIN).as_deref(),
    );
    if let Err(reason) = verdict {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "jsonrpc": "2.0",
                "error": {
                    "code": -32000,
                    "message": format!("{reason}; see {ALLOWED_HOSTS_ENV}"),
                },
                "id": null,
            })),
        )
            .into_response();
    }
    next.run(request).await
}
