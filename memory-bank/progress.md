# Progress

## Overall Status

**Phase:** P2 complete (adapter mapping layer + real HTTPS transport).

## Completed

- [x] Repository baseline, `main`/`develop`/`feature/001-penpotter-scaffold`
      branch layout, `tools/cargo-low.cmd`, `.gitignore`.
- [x] P1 scaffold: `penpotter-core` ports, `penpotter-mcp-server` transports
      (stdio, streamable HTTP, legacy HTTP+SSE), startup env contract, frozen
      catalog, `penpotter_info` stub tool.
- [x] P1 independent review (18 findings, none high/critical) and the fix round.
- [x] P2: `penpotter-adapter-penpot` — RPC catalog (get-file,
      get-project-files, get-projects, search-files), argument mapping,
      response/error mapping, config resolution, `PenpotDispatcher`,
      `RoutingDispatcher` in the server crate, catalog extended with 4 tools.
- [x] Real HTTPS transport: `ReqwestTransport` (blocking reqwest + rustls,
      30 s timeout) wired at the composition root, `UnavailableTransport` kept
      as fallback; loopback request/response tests cover token header, error
      bodies, non-JSON answers, empty bodies and timeouts.
- [x] `PENPOTTER_PENPOT_TOKEN` / `PENPOTTER_PENPOT_BASE_URL` added to the
      startup env inventory and the pinned fixture.

## In Progress

- (none)

## Planned

- [ ] Further Penpot RPCs (writes, teams) as the catalog grows.
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.
- [ ] Optional `PENPOTTER_PENPOT_TIMEOUT_MS` override.

## Known Issues

- `gitnexus-reindex` failed in the P1 completion gate; no index for this
  workspace yet.
- Connecting to a closed loopback port is reported as a timeout on this
  machine (the firewall drops instead of refusing), so that case cannot be
  asserted as `Unavailable` in tests.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — 79 tests green, clippy `-D warnings` clean.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Completed — 116 tests green, clippy `-D warnings` clean.

## Change Log

- 2026-12-28: P1 implemented in a plain guidance workflow, review findings
  fixed in a follow-up commit.
- 2026-12-28: P2 adapter mapping layer, catalog extension, routing dispatcher.
- 2026-12-28: P2 HTTPS transport (reqwest), env inventory extension.
