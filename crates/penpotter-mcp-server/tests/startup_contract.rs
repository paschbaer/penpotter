//! Startup env-contract scenarios: pinned defaults, loopback assertion, bearer
//! token, SSE limits and the pinned startup report fixture.

use std::path::PathBuf;

use penpotter_mcp_server::startup::{self, StartupConfig, Transport};
use serde_json::Value;

fn fixture() -> Value {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/compat/startup-report.json"
    ))
    .expect("pinned startup report fixture readable");
    serde_json::from_str(&raw).expect("fixture is json")
}

const ENV_KEYS: [&str; 9] = [
    "PENPOTTER_BIND_HOST",
    "PENPOTTER_WORKSPACE_ROOT",
    "PENPOTTER_AUTH_TOKEN",
    "PENPOTTER_SSE_KEEP_ALIVE_MS",
    "PENPOTTER_SSE_MAX_SESSIONS",
    "PENPOTTER_SSE_SESSION_IDLE_MS",
    "PENPOTTER_SSE_SESSION_MAX_LIFETIME_MS",
    "PORT",
    "KEEP_ALIVE_TIMEOUT_MS",
];

fn clear_env() {
    for key in ENV_KEYS {
        std::env::remove_var(key);
    }
}

#[test]
fn pinned_startup_report_matches_the_contract_field_for_field() {
    let cfg = StartupConfig {
        transport: Transport::Http,
        bind_host: "127.0.0.1".to_string(),
        port: 3003,
        workspace_root: PathBuf::from("D:/repos/penpotter"),
        auth_token: None,
        sse_keep_alive_ms: 15_000,
        sse_max_sessions: 32,
        sse_session_idle_ms: 900_000,
        sse_session_max_lifetime_ms: 28_800_000,
        keep_alive_timeout_ms: 65_000,
        headers_timeout_ms: 70_000,
        loopback_asserted: true,
    };
    let report = startup::startup_report(&cfg, &startup::health_payload());
    assert_eq!(report, fixture());
}

#[test]
fn env_defaults_and_overrides_resolve_as_documented() {
    clear_env();

    // Given no PENPOTTER_* variables: loopback default, stdio, port 3003.
    let cfg = StartupConfig::from_env(Transport::Stdio).expect("defaults resolve");
    assert_eq!(cfg.bind_host, "127.0.0.1");
    assert!(cfg.loopback_asserted);
    assert_eq!(cfg.port, 3003);
    assert_eq!(cfg.sse_keep_alive_ms, 15_000);
    assert_eq!(cfg.sse_max_sessions, 32);
    assert_eq!(cfg.sse_session_idle_ms, 900_000);
    assert_eq!(cfg.sse_session_max_lifetime_ms, 28_800_000);
    assert!(cfg.auth_token.is_none());

    // Given an explicit bind host: loopback assertion is skipped.
    std::env::set_var("PENPOTTER_BIND_HOST", "0.0.0.0");
    let cfg = StartupConfig::from_env(Transport::Http).expect("explicit host allowed");
    assert_eq!(cfg.bind_host, "0.0.0.0");
    assert!(!cfg.loopback_asserted);
    assert_eq!(cfg.transport, Transport::Http);

    // Given a bearer token and an SSE limit override: both are picked up.
    std::env::set_var("PENPOTTER_AUTH_TOKEN", "secret");
    std::env::set_var("PENPOTTER_SSE_MAX_SESSIONS", "7");
    let cfg = StartupConfig::from_env(Transport::Http).expect("overrides resolve");
    assert_eq!(cfg.auth_token.as_deref(), Some("secret"));
    assert_eq!(cfg.sse_max_sessions, 7);

    clear_env();
}

#[test]
fn loopback_assertion_rejects_non_loopback_hosts() {
    assert!(startup::assert_loopback("127.0.0.1").is_ok());
    assert!(startup::assert_loopback("localhost").is_ok());
    assert!(startup::assert_loopback("0.0.0.0").is_err());
    assert!(startup::assert_loopback("example.org").is_err());
}

#[test]
fn workspace_root_source_note_names_the_env_var_or_the_cwd_fallback() {
    let set = startup::workspace_root_source_note_with(Some("D:/ws".into()), None);
    assert!(set.contains("PENPOTTER_WORKSPACE_ROOT=D:/ws"), "{set}");
    let unset = startup::workspace_root_source_note_with(None, Some(PathBuf::from("D:/elsewhere")));
    assert!(unset.contains("PENPOTTER_WORKSPACE_ROOT unset"), "{unset}");
    assert!(unset.contains("D:/elsewhere"), "{unset}");
}
