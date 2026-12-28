# Progress

## Overall Status

**Phase:** P2 adapter mapping layer complete; real HTTP client outstanding.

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

## In Progress

- (none)

## Planned

- [ ] Real `PenpotHttp` implementation (TLS client dependency decision).
- [ ] Further Penpot RPCs (writes, teams) as the catalog grows.
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Known Issues

- `UnavailableTransport` is wired: `penpot_*` calls answer
  `upstream.transport_unavailable` until a real client exists.
- `gitnexus-reindex` failed in the P1 completion gate; no index for this
  workspace yet.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — 79 tests green, clippy `-D warnings` clean.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Mapping layer completed — 108 tests green, clippy clean. Real HTTP
client outstanding.

## Change Log

- 2026-12-28: P1 implemented in a plain guidance workflow, review findings
  fixed in a follow-up commit.
- 2026-12-28: P2 adapter mapping layer, catalog extension, routing dispatcher.
