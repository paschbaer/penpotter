# Progress

## Overall Status

**Phase:** P2 reviewed and fixed (guidance session
`session-180d0886-369e-4316-8085-c8ea6cbd663b`); completion record in progress.

## Completed

- [x] Repository baseline, `main`/`develop`/`feature/001-penpotter-scaffold`
      branch layout, `tools/cargo-low.cmd`, `.gitignore`.
- [x] P1 scaffold: `penpotter-core` ports, `penpotter-mcp-server` transports
      (stdio, streamable HTTP, legacy HTTP+SSE), startup env contract, frozen
      catalog, `penpotter_info` stub tool.
- [x] P1 independent review (18 findings, none high/critical) and the fix round.
- [x] P2: `penpotter-adapter-penpot` — 12 Penpot RPCs, argument/response
      mapping, `PenpotConfig`, `ReqwestTransport`, `PenpotDispatcher`,
      `RoutingDispatcher`, catalog extended to 13 tools.
- [x] P2 independent review (18 findings, no critical/high) and the fix round:
      bounded response read, redacted `PenpotRequest` Debug, token validation at
      config time (`contract.configuration_invalid`), redirects disabled,
      timeout clamp 100-120000 ms, blank `searchTerm` treated as absent, dead
      `mutates()`/wrapper removed, stronger mapping tests, catalog/mapper drift
      guard, token-redaction tests, `sse_primitives.rs` split into
      `sse_audit.rs`/`sse_session.rs`/`sse_registry.rs`, doc hygiene, `-32600`
      id echo unified across transports, startup report derives its transport,
      `--transport` rejects unknown values.

## In Progress

- (none)

## Planned

- [ ] Live smoke test of the write RPCs against a Penpot instance.
- [ ] Team operations (invitations, members, update-team) once their request
      schemas are confirmed.
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Known Issues

- `penpot_duplicate_file` sends only `file-id`; the Penpot endpoint docs list no
  parameter schema, so a required `name` cannot be ruled out (tracked as
  F-P2-1 in `remaining-work-plan.md`).
- `arch-gate` stays `required: false`; `gitnexus-reindex` failed in both
  sessions and no index exists for this workspace.
- Connecting to a closed loopback port is reported as a timeout on this
  machine (the firewall drops instead of refusing), so that transport branch is
  covered through the invalid-header case instead.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — 79 tests green, clippy `-D warnings` clean.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Completed — 149 tests green, clippy `-D warnings` clean.

## Change Log

- 2026-12-28: P1 implemented in a plain guidance workflow, review findings
  fixed in a follow-up commit.
- 2026-12-28: P2 adapter mapping layer, catalog extension, routing dispatcher.
- 2026-12-28: P2 HTTP transport, write RPCs, timeout, P1-low fixes, end-to-end
  test.
- 2026-12-28: P2 close-out workflow: independent review, medium findings fixed
  in a second commit, verification and completion evidence.
