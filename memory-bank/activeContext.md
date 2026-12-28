# Active Context

## Current Focus

P1 scaffold of the penpotter MCP server on `feature/001-penpotter-scaffold`,
with the P1 review findings resolved (medium findings fixed, lows tracked).

## Current State

- `crates/penpotter-core`: ports (`ToolDispatcher`, `ToolCatalog`,
  `ProgressEvent`/`ProgressSink`/`ProgressSinkFactory`,
  `PenpotterError`/`ErrorCode`).
- `crates/penpotter-mcp-server`: wire, stdio, streamable HTTP
  (+ auth/media/progress), legacy HTTP+SSE, startup env contract, frozen
  catalog, stub dispatcher (`penpotter_info`).
- Tests live in `crates/penpotter-mcp-server/tests/` (ports_contract,
  protocol_behavior, stdio_e2e, http_transport, legacy_sse_lifecycle,
  progress_stream, sse_primitives, startup_contract, structure) plus one
  in-module unit module (`sse/dispatch_tests.rs`). All 79 tests green,
  `clippy -D warnings` clean.
- Startup env contract: `PENPOTTER_BIND_HOST` (default `127.0.0.1`) is refused
  unless it is loopback; `PENPOTTER_ALLOW_NON_LOOPBACK=1` is the explicit
  opt-in for containers.
- `.guidance/operations.json`: `arch-gate` set to `required: false` (no
  GitNexus index for this workspace yet).

## Recent Decisions

- 2026-12-28: `arch-gate` is advisory until the workspace has an index.
- 2026-12-28: fail-closed bind-host semantics with an explicit opt-in instead of
  "explicit host skips the assertion".

## Next Actions

1. P2: `crates/penpotter-adapter-penpot` — Penpot REST API v2.17 client
   (token auth, `get-projects`, `get-file`, `get-project-files`,
   `search-files`) implementing `ToolDispatcher`.
2. Replace the stub catalog with the real Penpot tool catalog and regenerate
   `test-fixtures/tool-catalog.json`.
3. Work the open low-severity follow-ups in `remaining-work-plan.md` when their
   trigger points are reached.

## Open Questions

- Which Penpot REST endpoints are write-capable (needed for a mutation tool
  surface)? The Context7 corpus documents the read RPCs only.
- Should `arch-gate` be re-enabled once the workspace is indexed by GitNexus?
