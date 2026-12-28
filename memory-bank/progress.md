# Progress

## Overall Status

**Phase:** P3 spike prepared (change protocol through the REST API); run against
a live instance outstanding.

## Completed

- [x] Repository baseline, `main`/`develop` branch layout,
      `tools/cargo-low.cmd`, `.gitignore`.
- [x] P1 scaffold: `penpotter-core` ports, `penpotter-mcp-server` transports
      (stdio, streamable HTTP, legacy HTTP+SSE), startup env contract, frozen
      catalog, `penpotter_info` stub tool.
- [x] P1 review (18 findings) and fix round.
- [x] P2: `penpotter-adapter-penpot` — 12 RPCs, argument/response mapping,
      config + timeout, `ReqwestTransport` (reqwest/rustls, response cap,
      redirects off), `RoutingDispatcher` in the server crate, catalog with 13
      tools.
- [x] P2 reviews (two rounds) and fix commits `d54f488`, `b368b69`.
- [x] Merge `feature/001-penpotter-scaffold` into `develop` (fast-forward).
- [x] P3 spike: `files.rs` (revision, pages, shape selection, `mod_obj_set`,
      `update_file_body`, `new_session_id`), `spike.rs` (read → change → read
      back with a verdict), `penpotter-spike` binary, 14 new tests.

- [x] Spike hardening: default RPC prefix `/api/rpc/command/`
      (`PENPOTTER_PENPOT_PATH_PREFIX`), URL in upstream errors, `--probe`.

- [x] Live API discovery: prefix, JSON negotiation, body keys, `pagesIndex`
      structure (probes `--probe`, `--probe-rpcs`, `--probe-shapes`, `--inspect`).
- [x] `--shapes`: lists the addressable shapes of a file.

## In Progress

- [ ] Live run of `penpotter-spike` against a Penpot instance.

## Planned

- [ ] Promote the change builders into MCP tools (`penpot_update_shape`, then
      `penpot_create_shape` via `add-obj`).
- [ ] Resolve F-P2-1 (`duplicate-file` parameters) with the live run.
- [ ] Team operations (invitations, members, `update-team`).
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Known Issues

- `gitnexus-reindex` failed in the P1 completion gate; no index for this
  workspace yet.
- Connecting to a closed loopback port is reported as a timeout on this
  machine (the firewall drops instead of refusing).
- The change protocol is modelled from the Penpot backend sources
  (`files_update.clj`, `changes.cljc`); no live confirmation yet.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — merged into `develop`.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Completed — 154 tests green, clippy clean, merged into `develop`.

### Milestone 3: Change protocol (P3)

**Status:** Spike prepared — 168 tests green, clippy clean; live run pending.

## Change Log

- 2026-12-28: P1 implemented in a plain guidance workflow, review findings
  fixed in follow-up commits.
- 2026-12-28: P2 adapter mapping layer, HTTPS transport, write RPCs, timeout
  configuration, two review rounds.
- 2026-12-28: merged to `develop`; `feature/002-penpotter-change-protocol`
  started with the change-protocol spike.

- 2026-12-28: spike learned the live API: `/api/rpc/command/` prefix, JSON via
  `Accept: application/json`, per-RPC body keys pinned by `--probe-rpcs`
  (`id` vs `file-id` vs `project-id`; `delete-*` use `id`), `--probe-shapes`
  for candidate bodies, typed key inventory for an unknown file-answer shape.
  Tests: 178 green, clippy clean.
