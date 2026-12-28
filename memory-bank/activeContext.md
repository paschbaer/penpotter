# Active Context

## Current Focus

P2 close-out in the guidance workflow session
`session-180d0886-369e-4316-8085-c8ea6cbd663b` on
`feature/001-penpotter-scaffold`: independent review done, medium findings
fixed.

## Current State

- `crates/penpotter-core`: ports (`ToolDispatcher`, `ToolCatalog`,
  `ProgressEvent`/`ProgressSink`/`ProgressSinkFactory`, `PenpotterError` +
  `ErrorCode` incl. `ConfigurationMissing`, `ConfigurationInvalid`,
  `TransportUnavailable`, `UpstreamUnauthorized`, `UpstreamFailed`).
- `crates/penpotter-adapter-penpot`: 12 RPCs, body mapping, response mapping,
  `PenpotConfig` (token validated as header-safe, Debug redacted),
  `PenpotHttp` port, `ReqwestTransport` (blocking reqwest + rustls, redirects
  disabled, response capped at 8 MiB, timeout clamped 100-120000 ms),
  `UnavailableTransport` fallback, `PenpotDispatcher`.
- `crates/penpotter-mcp-server`: wire (validates the JSON-RPC frame shape,
  `-32600` for non-object bodies and missing/non-string `method`),
  stdio, streamable HTTP, legacy HTTP+SSE, startup env contract, frozen catalog
  (13 tools), `RoutingDispatcher`, composition root in `main.rs`.
- Tests: 154 green across the workspace; `clippy -D warnings` clean.
- `memory-bank/remaining-work-plan.md`: one open follow-up (F-P2-1), one
  accepted observation (R16).

## Recent Decisions

- 2026-12-28: JSON-RPC frame validation and the `-32600` frame builder live in
  `wire.rs`; HTTP and SSE reuse it, so both transports answer identically.
- 2026-12-28: retryability is part of the agent-facing error text
  (` (retryable)`) instead of a separate payload field.
- 2026-12-28: the Penpot token is validated when configuration is resolved
  (`contract.configuration_invalid`) instead of failing later in the transport.
- 2026-12-28: the response body is read through a hard 8 MiB cap and redirects
  are not followed.

## Next Actions

1. Live smoke test of the write RPCs against a Penpot instance (also settles
   F-P2-1: whether `duplicate-file` needs a `name`).
2. Team operations (invitations, members, update-team) once their request
   schemas are confirmed.
3. Re-enable `arch-gate` after a GitNexus index for this workspace exists.
