# Active Context

## Current Focus

P2: the Penpot REST API (v2.17) adapter — mapping layer behind the `PenpotHttp`
port — is implemented on `feature/001-penpotter-scaffold`.

## Current State

- `crates/penpotter-core`: ports (`ToolDispatcher`, `ToolCatalog`,
  `ProgressEvent`/`ProgressSink`/`ProgressSinkFactory`, `PenpotterError` +
  `ErrorCode` incl. `ConfigurationMissing`, `TransportUnavailable`,
  `UpstreamUnauthorized`, `UpstreamFailed`).
- `crates/penpotter-adapter-penpot`: `PenpotCommand` (get-file,
  get-project-files, get-projects, search-files), `build_body` (camelCase MCP
  arguments → kebab-case RPC body, unknown arguments rejected),
  `response::{map_response, error_for_status, from_transport_error}`,
  `PenpotConfig` (env `PENPOTTER_PENPOT_TOKEN`, `PENPOTTER_PENPOT_BASE_URL`),
  `PenpotDispatcher` (tool name → RPC → `PenpotHttp::post_json`),
  `UnavailableTransport` placeholder, `RecordingHttp` fake in tests.
- `crates/penpotter-mcp-server`: `routing::RoutingDispatcher` routes
  `penpotter_info` to the stub and every other tool to the Penpot dispatcher;
  `main.rs` is the only place that wires concrete types.
- Tool catalog: `penpotter_info` plus the four `penpot_*` tools.
- Tests: 108 green across the workspace, `clippy -D warnings` clean.

## Recent Decisions

- 2026-12-28: the adapter is a pure mapping layer; the real TLS client is a
  follow-up (no HTTP-client dependency added), `UnavailableTransport` reports
  `upstream.transport_unavailable`.
- 2026-12-28: missing Penpot credentials are reported per call
  (`contract.configuration_missing`), not at startup, so the frozen catalog
  stays valid without a token.

## Next Actions

1. Replace `UnavailableTransport` with a real TLS client behind `PenpotHttp`
   (needs an HTTP-client dependency decision).
2. Add the remaining Penpot RPCs to `PenpotCommand` + catalog as needed
   (project/file writes, teams).
3. Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Open Questions

- Which HTTP client (reqwest vs. ureq + rustls) for the real transport?
- `PENPOTTER_PENPOT_TOKEN` handling in the startup env inventory: currently only
  documented in README, not in `startup::env_contract()`.
