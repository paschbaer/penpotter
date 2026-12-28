//! Env-contract startup: env parsing with pinned names and defaults, the
//! fail-closed loopback assertion, and the startup report.

use std::path::PathBuf;

use serde_json::{json, Value};

mod report;

pub use report::{env_contract, startup_report};

pub const SERVER_NAME: &str = "penpotter";
pub const SERVER_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Stdio,
    Http,
}

impl Transport {
    /// Stable wire name of the transport (`http` or `stdio`).
    pub fn as_str(self) -> &'static str {
        match self {
            Transport::Http => "http",
            Transport::Stdio => "stdio",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StartupConfig {
    pub transport: Transport,
    pub bind_host: String,
    pub port: u16,
    pub workspace_root: PathBuf,
    pub auth_token: Option<String>,
    pub sse_keep_alive_ms: u64,
    /// Maximum concurrent legacy HTTP+SSE sessions.
    pub sse_max_sessions: usize,
    /// Idle timeout of a legacy SSE session in milliseconds.
    pub sse_session_idle_ms: u64,
    /// Absolute lifetime of a legacy SSE session in milliseconds.
    pub sse_session_max_lifetime_ms: u64,
    pub keep_alive_timeout_ms: u64,
    pub headers_timeout_ms: u64,
    /// True when the bind host was defaulted (loopback assertion applied); an
    /// explicit PENPOTTER_BIND_HOST is the operator opt-out (containers).
    pub loopback_asserted: bool,
}

impl StartupConfig {
    /// Pinned env resolution:\n    /// - `PENPOTTER_BIND_HOST`: default 127.0.0.1.
    /// - `PENPOTTER_ALLOW_NON_LOOPBACK`: operator opt-in (1/true) for a
    ///   non-loopback bind host; without it such a host is refused.
    /// - `PORT`: default 3003 (unparsable/empty/0 -> 3003).
    /// - `PENPOTTER_WORKSPACE_ROOT`: env or cwd.
    /// - `PENPOTTER_AUTH_TOKEN`: any value enables bearer auth.
    /// - `PENPOTTER_SSE_*`: positive number wins, otherwise the default.
    pub fn from_env(transport: Transport) -> Result<Self, String> {
        let bind_host = env_nonempty("PENPOTTER_BIND_HOST")
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let loopback_asserted = !env_flag("PENPOTTER_ALLOW_NON_LOOPBACK");
        if loopback_asserted {
            assert_loopback(&bind_host)?;
        }
        let port = node_number_or(env_raw("PORT"), 3003.0);
        let port = u16::try_from(port as i64).map_err(|_| format!("PORT out of range: {port}"))?;
        let workspace_root = env_nonempty("PENPOTTER_WORKSPACE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        Ok(Self {
            transport,
            bind_host,
            port,
            workspace_root,
            auth_token: env_raw("PENPOTTER_AUTH_TOKEN"),
            sse_keep_alive_ms: node_positive_or(env_raw("PENPOTTER_SSE_KEEP_ALIVE_MS"), 15_000),
            sse_max_sessions: node_positive_or(
                env_raw("PENPOTTER_SSE_MAX_SESSIONS"),
                crate::sse::session::Limits::DEFAULT_MAX_SESSIONS as u64,
            ) as usize,
            sse_session_idle_ms: node_positive_or(
                env_raw("PENPOTTER_SSE_SESSION_IDLE_MS"),
                crate::sse::session::Limits::DEFAULT_IDLE.as_millis() as u64,
            ),
            sse_session_max_lifetime_ms: node_positive_or(
                env_raw("PENPOTTER_SSE_SESSION_MAX_LIFETIME_MS"),
                crate::sse::session::Limits::DEFAULT_MAX_LIFETIME.as_millis() as u64,
            ),
            keep_alive_timeout_ms: node_number_or(env_raw("KEEP_ALIVE_TIMEOUT_MS"), 65_000.0)
                as u64,
            headers_timeout_ms: node_number_or(env_raw("KEEP_ALIVE_TIMEOUT_MS"), 65_000.0) as u64
                + 5_000,
            loopback_asserted,
        })
    }

    /// The pinned ready line emitted once the HTTP listener is bound.
    pub fn ready_line(&self) -> String {
        format!(
            "[{SERVER_NAME}] {} ready on {}://{}:{}/mcp (workspace: {})",
            self.transport_name(),
            self.scheme(),
            self.bind_host,
            self.port,
            self.workspace_root.display()
        )
    }

    fn transport_name(&self) -> &'static str {
        self.transport.as_str()
    }

    fn scheme(&self) -> &'static str {
        "http"
    }
}

/// Human-readable note naming where the workspace root came from.
pub fn workspace_root_source_note() -> String {
    workspace_root_source_note_with(
        std::env::var("PENPOTTER_WORKSPACE_ROOT").ok(),
        std::env::current_dir().ok(),
    )
}

/// [`workspace_root_source_note`] over injected inputs (testable).
pub fn workspace_root_source_note_with(env: Option<String>, cwd: Option<PathBuf>) -> String {
    match env {
        Some(value) if !value.trim().is_empty() => {
            format!("workspace root source: PENPOTTER_WORKSPACE_ROOT={value}")
        }
        _ => format!(
            "workspace root source: PENPOTTER_WORKSPACE_ROOT unset — cwd fallback: {}",
            cwd.map(|p| p.display().to_string())
                .unwrap_or_else(|| "<unresolvable cwd>".to_string())
        ),
    }
}

/// Fail-closed guard: a defaulted bind host must be a loopback address.
pub fn assert_loopback(host: &str) -> Result<(), String> {
    match host {
        "127.0.0.1" | "::1" | "localhost" => Ok(()),
        other => Err(format!(
            "configuration_invalid: refusing to bind non-loopback host: {other} \
             (set PENPOTTER_ALLOW_NON_LOOPBACK=1 to allow it, e.g. for container port-mapping)"
        )),
    }
}

/// Service-identity health payload served by `GET /health`.
pub fn health_payload() -> Value {
    json!({
        "status": "ok",
        "name": SERVER_NAME,
        "version": SERVER_VERSION,
    })
}

fn env_raw(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Truthy flag (`1`, `true`, `yes`, case-insensitive); anything else is false.
fn env_flag(name: &str) -> bool {
    match env_raw(name) {
        Some(value) => matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        ),
        None => false,
    }
}

fn node_number_or(raw: Option<String>, default: f64) -> f64 {
    match raw {
        Some(s) => {
            let n: f64 = s.trim().parse().unwrap_or(f64::NAN);
            if n.is_nan() || n == 0.0 {
                default
            } else {
                n
            }
        }
        None => default,
    }
}

fn node_positive_or(raw: Option<String>, default: u64) -> u64 {
    match raw {
        Some(s) => {
            let n: f64 = s.trim().parse().unwrap_or(f64::NAN);
            if n.is_nan() || n <= 0.0 {
                default
            } else {
                n as u64
            }
        }
        None => default,
    }
}
