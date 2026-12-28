# Active Context

## Current Focus

P1 and P2 are complete on `feature/001-penpotter-scaffold`; the open low/info
findings of the P1 review are closed and the composed binary has an
end-to-end test.

## Current State

- `crates/penpotter-core`: ports (`ToolDispatcher`, `ToolCatalog`,
  `ProgressEvent`/`ProgressSink`/`ProgressSinkFactory`, `PenpotterError` +
  `ErrorCode`). `PenpotterError::text()` is the single agent-facing rendering
  (code + message + ` (retryable)` marker).
- `crates/penpotter-adapter-penpot`: 12 Penpot RPCs (`PenpotCommand`), body
  mapping (`body.rs`), response/error mapping, `PenpotConfig`
  (`PENPOTTER_PENPOT_TOKEN`, `PENPOTTER_PENPOT_BASE_URL`,
  `PENPOTTER_PENPOT_TIMEOUT_MS`), `PenpotDispatcher`, `PenpotHttp` port,
  `ReqwestTransport`, `UnavailableTransport` fallback.
- `crates/penpotter-mcp-server`: wire (validates the frame shape: `-32600`
  for non-object bodies and missing/ non-string `method`), stdio, streamable
  HTTP, legacy HTTP+SSE, startup env contract, frozen catalog (13 tools),
  `RoutingDispatcher`, composition root in `main.rs`.
- Tests: 139 green across the workspace (incl. `tests/end_to_end.rs`, which
  spawns the binary and proxies `penpot_get_teams` to a loopback fake server),
  `clippy -D warnings` clean.
- `memory-bank/remaining-work-plan.md`: no open review follow-ups.

## Recent Decisions

- 2026-12-28: JSON-RPC frame validation lives in `wire.rs`, so stdio and HTTP
  answer `-32600` identically.
- 2026-12-28: retryability is part of the agent-facing error text
  (` (retryable)`) instead of a separate payload field.

## Next Actions

1. Live smoke test of the write RPCs against a Penpot instance (request field
   names of rename/duplicate/delete come from the endpoint docs only).
2. Team operations (invitations, members, update-team) once their request
   schemas are confirmed.
3. Re-enable `arch-gate` after a GitNexus index for this workspace exists.
