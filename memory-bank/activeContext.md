# Active Context

## Current Focus

P2 is complete on `feature/001-penpotter-scaffold`: the Penpot REST API (v2.17)
adapter covers reads, project/file writes and the team listing, and the HTTP
timeout is configurable.

## Current State

- `crates/penpotter-core`: ports (`ToolDispatcher`, `ToolCatalog`,
  `ProgressEvent`/`ProgressSink`/`ProgressSinkFactory`, `PenpotterError` +
  `ErrorCode` incl. `ConfigurationMissing`, `TransportUnavailable`,
  `UpstreamUnauthorized`, `UpstreamFailed`).
- `crates/penpotter-adapter-penpot`:
  - `PenpotCommand` with 12 commands — get-file, get-project-files, get-projects,
    get-teams, search-files, create-file, rename-file, duplicate-file,
    delete-file, create-project, rename-project, delete-project;
    `PenpotCommand::mutates()` marks the 7 write commands.
  - `body` module: camelCase MCP arguments → kebab-case RPC body, unknown
    arguments rejected, `name` limited to 1..=250 characters (Penpot's schema),
    optional `isShared` boolean for create-file.
  - `response::{map_response, error_for_status, from_transport_error}`,
    `PenpotConfig` (`PENPOTTER_PENPOT_TOKEN`, `PENPOTTER_PENPOT_BASE_URL`),
    `PenpotDispatcher`, `PenpotHttp` port, `ReqwestTransport` (blocking reqwest,
    rustls) with `resolve_timeout`/`timeout_from_env`
    (`PENPOTTER_PENPOT_TIMEOUT_MS`, default 30 s) and `UnavailableTransport`.
- `crates/penpotter-mcp-server`: `RoutingDispatcher` routes `penpotter_info` to
  the stub and every other tool to the Penpot dispatcher; `main.rs` is the only
  place that wires concrete types (and passes `timeout_from_env()` into the
  transport).
- Tool catalog: 13 tools (`penpotter_info` + 12 `penpot_*`).
- Startup env inventory: `PENPOTTER_PENPOT_TOKEN`, `PENPOTTER_PENPOT_BASE_URL`,
  `PENPOTTER_PENPOT_TIMEOUT_MS`; pinned fixture matches.
- Tests: 133 green across the workspace, `clippy -D warnings` clean.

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
- 2026-12-28: write RPCs are exposed without a separate opt-in; the catalog
  names and `PenpotCommand::ALL` are kept in sync by an adapter test.
- 2026-12-28: parameter names follow Penpot's kebab-case schema convention
  (`file-id`, `project-id`, `team-id`, `is-shared`); `create-file` and
  `create-project` are confirmed against the backend schemas, the rename /
  delete / duplicate id-only bodies are derived from the endpoint docs and need
  a live-instance check.

## Next Actions

1. Live smoke test against a Penpot instance with a real token: verify the write
   RPC parameter names (`rename-file`, `duplicate-file`, `delete-*`).
2. Team operations (invitations, members, `update-team`) were deferred: they are
   permission-heavy and their request schemas were not confirmed.
3. Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Open Questions

- Should destructive tools (`penpot_delete_*`) get an explicit approval flag or
  stay plain MCP tools?
