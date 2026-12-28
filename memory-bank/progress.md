# Progress

## Overall Status

**Phase:** P2 complete; P1 review follow-ups closed; no open tasks on this
branch except the deferred items below.

## Completed

- [x] Repository baseline, `main`/`develop`/`feature/001-penpotter-scaffold`
      branch layout, `tools/cargo-low.cmd`, `.gitignore`.
- [x] P1 scaffold: `penpotter-core` ports, `penpotter-mcp-server` transports
      (stdio, streamable HTTP, legacy HTTP+SSE), startup env contract, frozen
      catalog, `penpotter_info` stub tool.
- [x] P1 independent review (18 findings, none high/critical) and the fix round.
- [x] P2: `penpotter-adapter-penpot` — RPC catalog, argument mapping,
      response/error mapping, config resolution, `PenpotDispatcher`,
      `RoutingDispatcher` in the server crate.
- [x] Real HTTPS transport: `ReqwestTransport` (blocking reqwest + rustls) wired
      at the composition root, `UnavailableTransport` kept as fallback.
- [x] Penpot env contract: `PENPOTTER_PENPOT_TOKEN`, `PENPOTTER_PENPOT_BASE_URL`
      and `PENPOTTER_PENPOT_TIMEOUT_MS` in the startup env inventory, the pinned
      fixture and README.
- [x] 8 additional RPCs: get-teams, create/rename/delete project,
      create/rename/duplicate/delete file — catalog now 13 tools, adapter test
      keeps catalog and `PenpotCommand::ALL` in sync.
- [x] Remaining P1 review lows closed: uniform `-32600` frame validation,
      ` (retryable)` projection, unused catalog helpers removed, transport
      surface tests (`DELETE /mcp`, `mcp-session-id`).
- [x] End-to-end test of the composed binary over stdio against a loopback
      fake Penpot endpoint.

## In Progress

- (none)

## Planned

- [ ] Live smoke test of the write RPCs against a Penpot instance.
- [ ] Team operations (invitations, members, update-team) once their request
      schemas are confirmed.
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Known Issues

- `gitnexus-reindex` failed in the P1 completion gate; no index for this
  workspace yet.
- Connecting to a closed loopback port is reported as a timeout on this
  machine (the firewall drops instead of refusing), so that case cannot be
  asserted as `Unavailable` in tests.
- `rename-file`, `rename-project`, `duplicate-file` and the delete commands are
  mapped from the endpoint docs; their exact request fields still need a
  live-instance confirmation.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — clippy `-D warnings` clean.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Completed — 139 tests green, clippy `-D warnings` clean.

## Change Log

- 2026-12-28: P1 implemented in a plain guidance workflow, review findings
  fixed in a follow-up commit.
- 2026-12-28: P2 adapter mapping layer, catalog extension, routing dispatcher.
- 2026-12-28: P2 HTTPS transport (reqwest), env inventory extension.
- 2026-12-28: P2 write RPCs, team listing, `PENPOTTER_PENPOT_TIMEOUT_MS`.
- 2026-12-28: P1 review lows closed, end-to-end binary test added.
