# Progress

## Overall Status

**Phase:** P3 spike — the change protocol works live for `mod-obj`; `add-obj` is
schema-confirmed but still needs a scratch file for the end-to-end run.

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
- [x] Live run against design.penpot.app: `probe` (HTTP 200 on
      `/api/rpc/command/`), `shapes` (2213 shapes), `probe-shapes` (all 12 RPC
      bodies pass validation → F-P2-1 settled), `rename` (mod-obj proven live,
      revn 63 → 64, shape restored to "Text").
- [x] `add-obj` schema probed live (`probe-shapes <file-id>`): missing
      `x`/`y`/`width`/`height`, then `selrect`, named by the malli path; the
      complete candidate is accepted (HTTP 200). `files::add_obj`,
      `files::shape_keys_lines`, `spike::probe_add_obj`, 6 tests.

## In Progress

- [ ] End-to-end `add-obj`: needs a scratch file (blocked, see F-P4-1 in
      `remaining-work-plan.md`).

## Planned

- [ ] Promote the change builders into MCP tools (`penpot_update_shape`, then
      `penpot_create_shape` via `add-obj`).
- [ ] Team operations (invitations, members, `update-team`).
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Known Issues

- `gitnexus-reindex` failed in the P1 completion gate; no index for this
  workspace yet.
- Connecting to a closed loopback port is reported as a timeout on this
  machine (the firewall drops instead of refusing).
- The `add-obj` probe bumped the design file's revn 65 → 67 without
  approval and without leaving a visible shape; tracked as F-P4-1.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — merged into `develop`.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Completed — 154 tests green, clippy clean, merged into `develop`.

### Milestone 3: Change protocol (P3)

**Status:** In progress — 188 tests green, clippy clean; `mod-obj` proven live,
`add-obj` schema-confirmed, end-to-end `add-obj` pending a scratch file.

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
- 2026-12-28: live write path: `mod-obj` rename applied and verified by
  read-back; the spike CLI switched to positional subcommands for the sandbox
  allowlist. `add-obj` probed against the live instance: the malli paths name
  `:obj :x` then `:obj :selrect` as required, the complete geometry candidate
  is accepted; the probe also bumped the design file's revn twice (F-P4-1),
  so write probes stay on scratch files. Tests: 188 green, clippy clean.
