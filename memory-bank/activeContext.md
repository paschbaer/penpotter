# Active Context

## Current Focus

P2 is complete: the Penpot REST API (v2.17) adapter with mapping layer and a
real HTTPS transport (`ReqwestTransport`) is implemented on
`feature/001-penpotter-scaffold`.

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
  `PenpotDispatcher`, `PenpotHttp` port, `ReqwestTransport` (blocking reqwest,
  rustls, 30 s timeout) and the `UnavailableTransport` fallback.
- `crates/penpotter-mcp-server`: `routing::RoutingDispatcher` routes
  `penpotter_info` to the stub and every other tool to the Penpot dispatcher;
  `main.rs` is the only place that wires concrete types.
- Startup env inventory now lists `PENPOTTER_PENPOT_TOKEN` and
  `PENPOTTER_PENPOT_BASE_URL`; the pinned fixture was regenerated.
- Tests: 116 green across the workspace, `clippy -D warnings` clean.

## Recent Decisions

- 2026-12-28: `reqwest` (blocking + rustls) is the HTTP client; it resolves
  from the local cargo cache, so no network is needed to build.
- 2026-12-28: missing Penpot credentials are reported per call
  (`contract.configuration_missing`), not at startup, so the frozen catalog
  stays valid without a token.
- 2026-12-28: a transport timeout maps to `upstream.error` with
  `retryable = true`; a host that cannot be reached maps to
  `upstream.transport_unavailable`.
- 2026-12-28: the startup env inventory is the single documented env contract;
  new variables must be added there, in the fixture and in README together.

## Next Actions

1. Add the remaining Penpot RPCs to `PenpotCommand` + catalog as needed
   (project/file writes, teams).
2. Re-enable `arch-gate` once the workspace is GitNexus-indexed.
3. Consider a timeout override (`PENPOTTER_PENPOT_TIMEOUT_MS`) if operators
   need it.

## Open Questions

- Which further Penpot RPCs belong in the catalog, and do write operations
  need an explicit opt-in flag?
- The 30 s transport timeout is a constant; expose it as env if required.
