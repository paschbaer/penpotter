//! penpotter-mcp-server binary — composition root: MCP transports over the
//! ToolDispatcher port with the frozen-catalog tool surface.
//!
//! Entry selection:
//! - stdio (default) — the transcript-loop transport,
//! - streamable HTTP — via `--http` / `--transport http` or
//!   `PENPOTTER_TRANSPORT=http`,
//! - `--print-startup-report` — emits the startup report JSON (field-for-field
//!   comparable against the pinned fixture).

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use penpotter_adapter_penpot::{
    timeout_from_env, PenpotDispatcher, PenpotHttp, ReqwestTransport, UnavailableTransport,
};
use penpotter_core::ToolDispatcher;
use penpotter_mcp_server::http::guard::HostGuard;
use penpotter_mcp_server::http::{self, HttpState};
use penpotter_mcp_server::registration::{self, ToolRegistry};
use penpotter_mcp_server::routing::RoutingDispatcher;
use penpotter_mcp_server::sse::audit::StderrAudit;
use penpotter_mcp_server::sse::dispatch::WireDispatch;
use penpotter_mcp_server::sse::session::Limits;
use penpotter_mcp_server::sse::SseState;
use penpotter_mcp_server::startup::{self, StartupConfig, Transport};
use penpotter_mcp_server::stdio;
use penpotter_mcp_server::stub::StubDispatcher;
use serde_json::Value;

/// Tool names answered by the identity dispatcher; everything else belongs to
/// the Penpot backend.
const IDENTITY_TOOLS: [&str; 1] = ["penpotter_info"];

fn fatal(msg: &str) -> ! {
    let _ = writeln!(std::io::stderr(), "fatal: {msg}");
    std::process::exit(1);
}

fn build_registry(catalog_path: Option<&str>) -> ToolRegistry {
    match catalog_path {
        Some(p) => match registration::from_catalog_path(std::path::Path::new(p)) {
            Ok(r) => r,
            Err(e) => fatal(&format!("tool catalog: {e}")),
        },
        None => registration::embedded(),
    }
}

/// Builds the HTTPS transport of the Penpot adapter; when the client cannot be
/// constructed the adapter falls back to a transport that reports the reason on
/// every `penpot_*` call instead of failing the process.
fn build_penpot_http() -> Arc<dyn PenpotHttp> {
    match ReqwestTransport::new(timeout_from_env()) {
        Ok(transport) => Arc::new(transport),
        Err(error) => {
            let _ = writeln!(
                std::io::stderr(),
                "warning: HTTPS client unavailable ({error}); penpot_* tools will fail"
            );
            Arc::new(UnavailableTransport::new(error.to_string()))
        }
    }
}

/// Wires the composed dispatcher: `penpotter_info` answers locally, every other
/// tool is routed to the Penpot REST adapter (which reports missing credentials
/// per call instead of failing at startup).
fn build_dispatcher(transport: &'static str) -> Arc<dyn ToolDispatcher> {
    let backend: Arc<dyn ToolDispatcher> = Arc::new(PenpotDispatcher::from_env(build_penpot_http()));
    Arc::new(RoutingDispatcher::new(
        Arc::new(StubDispatcher::new(transport)),
        IDENTITY_TOOLS.to_vec(),
        backend,
    ))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut catalog_path: Option<String> = None;
    let mut flag_http = false;
    let mut explicit_transport: Option<bool> = None;
    let mut print_report = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--http" => flag_http = true,
            "--print-startup-report" => print_report = true,
            "--transport" => match args.next().as_deref() {
                Some("http") => explicit_transport = Some(true),
                Some("stdio") => explicit_transport = Some(false),
                other => fatal(&format!(
                    "--transport expects http or stdio, got {}",
                    other.unwrap_or("<missing>")
                )),
            },
            other if !other.starts_with('-') && catalog_path.is_none() => {
                catalog_path = Some(other.to_string());
            }
            _ => {}
        }
    }
    let wants_http = explicit_transport.unwrap_or(
        flag_http || std::env::var("PENPOTTER_TRANSPORT").as_deref() == Ok("http"),
    );

    let transport = if wants_http {
        Transport::Http
    } else {
        Transport::Stdio
    };
    if print_report {
        run_print_startup_report(transport);
    }
    if wants_http {
        run_http(catalog_path.as_deref());
    }
    run_stdio(catalog_path.as_deref());
}

fn run_print_startup_report(transport: Transport) {
    let cfg = match StartupConfig::from_env(transport) {
        Ok(c) => c,
        Err(e) => fatal(&e),
    };
    let health = startup::health_payload();
    let report = startup::startup_report(&cfg, &health);
    println!("{report}");
    std::process::exit(0);
}

fn run_http(catalog_path: Option<&str>) {
    let cfg = match StartupConfig::from_env(Transport::Http) {
        Ok(c) => c,
        Err(e) => fatal(&e),
    };
    let registry = build_registry(catalog_path);
    let tools: Value = registry.tools_list_value();
    let dispatcher: Arc<dyn ToolDispatcher> = build_dispatcher("http");
    let limits = match Limits::new(
        cfg.sse_max_sessions,
        Duration::from_millis(cfg.sse_session_idle_ms),
        Duration::from_millis(cfg.sse_session_max_lifetime_ms),
    ) {
        Ok(limits) => limits,
        Err(error) => fatal(&error.to_string()),
    };
    let sse = Arc::new(SseState::new(
        limits,
        Arc::new(StderrAudit),
        Arc::new(WireDispatch::new(
            Arc::clone(&dispatcher),
            tools.clone(),
        )),
        cfg.sse_keep_alive_ms,
        cfg.auth_token.clone(),
    ));
    let guard = match HostGuard::from_env() {
        Ok(guard) => guard,
        Err(error) => fatal(&error),
    };
    let state = Arc::new(HttpState {
        dispatcher,
        sse,
        tools,
        auth_token: cfg.auth_token.clone(),
        sse_keep_alive_ms: cfg.sse_keep_alive_ms,
        port: cfg.port,
        bind_host: cfg.bind_host.clone(),
        guard: Arc::new(guard),
    });
    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => fatal(&format!("runtime: {e}")),
    };
    if let Err(e) = rt.block_on(http::serve(&cfg, state)) {
        fatal(&e);
    }
    std::process::exit(0);
}

fn run_stdio(catalog_path: Option<&str>) {
    let registry = build_registry(catalog_path);
    let tools = registry.tools_list_value();
    let dispatcher: Arc<dyn ToolDispatcher> = build_dispatcher("stdio");
    stdio::run(&dispatcher, &tools);
}
