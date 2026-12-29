//! Reporting half of the startup module: the env-contract inventory and the
//! startup report (split out so both files stay well below the LOC budget).

use super::*;

/// The env-contract inventory (name, role, default, source) — must stay
/// identical to the pinned fixture's `env` table (asserted by the startup
/// contract test).
pub fn env_contract() -> Value {
    json!({
        "PORT": {
            "role": "http listen port",
            "default": 3004,
            "source": "startup.rs (PORT, unparsable/empty/0 -> 3004)",
        },
        "PENPOTTER_BIND_HOST": {
            "role": "bind host; non-loopback hosts require PENPOTTER_ALLOW_NON_LOOPBACK",
            "default": "127.0.0.1",
            "source": "startup.rs (assert_loopback fail-closed unless opted in)",
        },
        "PENPOTTER_ALLOW_NON_LOOPBACK": {
            "role": "operator opt-in (1/true) allowing a non-loopback bind host",
            "default": false,
            "source": "startup.rs (env_flag)",
        },
        "PENPOTTER_WORKSPACE_ROOT": {
            "role": "workspace root",
            "default": "process.cwd()",
            "source": "startup.rs (StartupConfig::from_env)",
        },
        "PENPOTTER_AUTH_TOKEN": {
            "role": "bearer token; when set, /mcp requires Authorization: Bearer <token>",
            "default": null,
            "source": "http/auth.rs (timing-safe digest compare)",
        },
        "PENPOTTER_ALLOWED_HOSTS": {
            "role": "comma-separated hostnames allowed in Host and Origin headers (default loopback; '*' allows any)",
            "default": ["localhost", "127.0.0.1", "[::1]"],
            "source": "http/guard.rs (HostGuard::from_env)",
        },
        "PENPOTTER_TRANSPORT": {
            "role": "transport selection; 'http' selects the streamable-HTTP transport",
            "default": "stdio",
            "source": "main.rs (wants_http)",
        },
        "PENPOTTER_PENPOT_TOKEN": {
            "role": "Penpot access token sent as Authorization: Token <token>; required by the penpot_* tools",
            "default": null,
            "source": "penpotter-adapter-penpot config.rs (PenpotConfig::from_lookup)",
        },
        "PENPOTTER_PENPOT_BASE_URL": {
            "role": "Penpot origin; RPC endpoints resolve to <base>/api/rpc/command/<rpc>",
            "default": "https://design.penpot.app",
            "source": "penpotter-adapter-penpot config.rs (PenpotConfig::from_lookup)",
        },
        "PENPOTTER_PENPOT_PATH_PREFIX": {
            "role": "RPC path prefix below the Penpot origin (default /api/rpc/command/)",
            "default": "/api/rpc/command/",
            "source": "penpotter-adapter-penpot config.rs (normalize_prefix)",
        },
        "PENPOTTER_PENPOT_TIMEOUT_MS": {
            "role": "Penpot HTTP request timeout in milliseconds",
            "default": 30000,
            "source": "penpotter-adapter-penpot reqwest_transport.rs (positive number wins, clamped 100..120000 ms, otherwise default)",
        },
        "PENPOTTER_SSE_KEEP_ALIVE_MS": {
            "role": "SSE keepalive interval during silence",
            "default": 15000,
            "source": "startup.rs (positive number wins, otherwise default)",
        },
        "PENPOTTER_SSE_MAX_SESSIONS": {
            "role": "maximum concurrent legacy SSE sessions",
            "default": 32,
            "source": "startup.rs (positive number wins, otherwise default)",
        },
        "PENPOTTER_SSE_SESSION_IDLE_MS": {
            "role": "legacy SSE session idle timeout in milliseconds",
            "default": 900000,
            "source": "startup.rs (positive number wins, otherwise default)",
        },
        "PENPOTTER_SSE_SESSION_MAX_LIFETIME_MS": {
            "role": "legacy SSE session absolute lifetime in milliseconds",
            "default": 28800000,
            "source": "startup.rs (positive number wins, otherwise default)",
        },
        "KEEP_ALIVE_TIMEOUT_MS": {
            "role": "HTTP server keepAliveTimeout (headersTimeout = +5000)",
            "default": 65000,
            "source": "startup.rs (number wins, otherwise default)",
        },
    })
}

/// The startup report: transport, endpoints, bind, keep-alive, ready line,
/// health payload and the env inventory.
pub fn startup_report(cfg: &StartupConfig, health: &Value) -> Value {
    json!({
        "transport": cfg.transport.as_str(),
        "endpoints": { "mcp": "/mcp", "health": "/health" },
        "bind": {
            "host": cfg.bind_host,
            "port": cfg.port,
            "loopbackAssert": cfg.loopback_asserted,
        },
        "keepAlive": {
            "sseKeepAliveMs": cfg.sse_keep_alive_ms,
            "serverKeepAliveTimeoutMs": cfg.keep_alive_timeout_ms,
            "headersTimeoutMs": cfg.headers_timeout_ms,
        },
        "startup": { "readyLine": cfg.ready_line() },
        "health": health,
        "env": env_contract(),
    })
}
