//! Startup env-contract scenarios: pinned defaults, loopback assertion, bearer
//! auth, SSE limits and the pinned startup report fixture.

use std::path::PathBuf;

use penpotter_mcp_server::startup::{self, StartupConfig, Transport};
use serde_json::{json, Value};

/// Workspace path rendered into the report; the fixture stores the
/// `__WORKSPACE__` placeholder instead of a machine-specific absolute path.
const FIXTURE_WORKSPACE: &str = "C:/fixture/workspace";

fn fixture() -> Value {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/compat/startup-report.json"
    ))
    .expect("pinned startup report fixture readable");
    serde_json::from_str(&raw.replace("__WORKSPACE__", FIXTURE_WORKSPACE)).expect("fixture is json")
}

fn config(transport: Transport) -> StartupConfig {
    StartupConfig {
        transport,
        bind_host: "127.0.0.1".to_string(),
        port: 3004,
        workspace_root: PathBuf::from(FIXTURE_WORKSPACE),
        auth_token: None,
        sse_keep_alive_ms: 15_000,
        sse_max_sessions: 32,
        sse_session_idle_ms: 900_000,
        sse_session_max_lifetime_ms: 28_800_000,
        keep_alive_timeout_ms: 65_000,
        headers_timeout_ms: 70_000,
        loopback_asserted: true,
    }
}

const ENV_KEYS: [&str; 12] = [
    "PENPOTTER_PENPOT_TIMEOUT_MS",
    "PENPOTTER_BIND_HOST",
    "PENPOTTER_ALLOW_NON_LOOPBACK",
    "PENPOTTER_WORKSPACE_ROOT",
    "PENPOTTER_AUTH_TOKEN",
    "PENPOTTER_ALLOWED_HOSTS",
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
    let report = startup::startup_report(&config(Transport::Http), &startup::health_payload());
    assert_eq!(report, fixture());
}

#[test]
fn stdio_report_names_the_stdio_transport() {
    let report = startup::startup_report(&config(Transport::Stdio), &startup::health_payload());
    assert_eq!(report["transport"], json!("stdio"));
    let ready = report["startup"]["readyLine"].as_str().expect("ready line");
    assert!(ready.starts_with("[penpotter] stdio ready"), "{ready}");
}

#[test]
fn env_defaults_and_overrides_resolve_as_documented() {
    clear_env();

    // Given no PENPOTTER_* variables: loopback default, stdio, port 3004.
    let cfg = StartupConfig::from_env(Transport::Stdio).expect("defaults resolve");
    assert_eq!(cfg.bind_host, "127.0.0.1");
    assert!(cfg.loopback_asserted);
    assert_eq!(cfg.port, 3004);
    assert_eq!(cfg.sse_keep_alive_ms, 15_000);
    assert_eq!(cfg.sse_max_sessions, 32);
    assert_eq!(cfg.sse_session_idle_ms, 900_000);
    assert_eq!(cfg.sse_session_max_lifetime_ms, 28_800_000);
    assert!(cfg.auth_token.is_none());

    // Given an explicit non-loopback host without the opt-in: refused.
    std::env::set_var("PENPOTTER_BIND_HOST", "0.0.0.0");
    let refused = StartupConfig::from_env(Transport::Http).expect_err("non-loopback refused");
    assert!(refused.contains("configuration_invalid"), "{refused}");
    assert!(refused.contains("PENPOTTER_ALLOW_NON_LOOPBACK"), "{refused}");

    // Given the explicit opt-in: the host is accepted and nothing is asserted.
    std::env::set_var("PENPOTTER_ALLOW_NON_LOOPBACK", "1");
    let cfg = StartupConfig::from_env(Transport::Http).expect("opt-in allows the host");
    assert_eq!(cfg.bind_host, "0.0.0.0");
    assert!(!cfg.loopback_asserted);
    assert_eq!(cfg.transport, Transport::Http);

    // Given a bearer credential and an SSE limit override: both are picked up.
    std::env::set_var("PENPOTTER_AUTH_TOKEN", "test-credential");
    std::env::set_var("PENPOTTER_SSE_MAX_SESSIONS", "7");
    let cfg = StartupConfig::from_env(Transport::Http).expect("overrides resolve");
    assert_eq!(cfg.auth_token.as_deref(), Some("test-credential"));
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
    let unset =
        startup::workspace_root_source_note_with(None, Some(PathBuf::from("D:/elsewhere")));
    assert!(unset.contains("PENPOTTER_WORKSPACE_ROOT unset"), "{unset}");
    assert!(unset.contains("D:/elsewhere"), "{unset}");
}
