# Active Context

## Current Focus

`feature/002-penpotter-change-protocol` — the spike that proves design edits
through the Penpot REST change protocol (`get-file` → `update-file`) without a
browser, a plugin or the Penpot MCP bridge. The `mod-obj` write path is proven
live; `add-obj` is schema-confirmed but not yet applied end to end.

## Current State

- `develop` holds the merged P1/P2 work (`b368b69`); the feature branch carries
  the spike commits.
- `crates/penpotter-adapter-penpot/src/files.rs`: file model subset
  (`FileRevision`, `pages`, `select_shape`, `find_shape`, `list_shapes`,
  `shape_keys_lines`) and the change builders (`mod_obj_set`, `add_obj`,
  `update_file_body`, `new_uuid`/`new_session_id`).
- `crates/penpotter-adapter-penpot/src/spike.rs`: read → change → read-back
  flow with a verdict line, plus `probe_add_obj` (candidate `add-obj` changes).
- `penpotter-spike` CLI (positional subcommands, so a sandbox network allowlist
  can cover `program` + `subcommand`): `probe`, `probe-rpcs`,
  `probe-shapes [file-id]`, `inspect <id>`, `shapes <id>`, `read <id>`,
  `rename <id> <name>`.
- Tests: 188 green (6 new in `tests/add_obj_probe.rs`), `clippy -D warnings`
  clean.

## Live findings (design.penpot.app, 2026-12-28)

- RPC path prefix `/api/rpc/command/` (`/api/main/` → 404).
- `Accept: application/json` is required; Penpot answers Transit by default.
- Body keys of all 12 adapter RPCs pass Penpot's `params-validation`
  (`probe-shapes`), so F-P2-1 is settled.
- `get-file` answers `data.pagesIndex` (camelCase) with the page objects and
  `data.pages` as an array of page ids; shapes are camelCase (`frameId`,
  `parentId`, `pageId`, `transformInverse`, `constraintsH`/`constraintsV`).
- `mod-obj` `set` on `name` applies (revn 63 → 64), verified by read-back.
- `add-obj`: an incomplete `obj` is rejected with the malli path of the missing
  key (`[:changes 0 :obj :x]`, then `[:changes 0 :obj :selrect]`); the complete
  candidate (kebab-case `id`/`page-id`/`frame-id`/`obj`, `obj` with
  `frame-id`, `parent-id`, `x`, `y`, `width`, `height`, `rotation`, `selrect`,
  `points`, `transform`, `transform-inverse`) answers HTTP 200.
- **A page id that does not exist is no safety net:** the complete candidate
  answered HTTP 200 and bumped the design file's revn 65 → 67 without leaving
  a visible shape (tracked as F-P4-1). Write probes go to a scratch file only.

## Recent Decisions

- 2026-12-28: design edits go through the documented RPC change protocol
  (`update-file`), never through the plugin/browser bridge.
- 2026-12-28: the spike touches one attribute of one shape and verifies by
  reading the file again.
- 2026-12-28: `penpotter-spike` keeps positional subcommands (the sandbox
  network allowlist matches `program` + first non-dash token).

## Next Actions

1. Obtain a scratch file (user decision: duplicate the file in the Penpot UI
   and hand over the id, or extend the sandbox allowlist with a
   `duplicate`/`create` subcommand) and verify an `add-obj` rect end to end
   (create → read back → remove).
2. Then build the semantic tool layer with compact outputs (never the raw
   2213-shape file): `penpot_list_shapes`, `penpot_get_shape`,
   `penpot_rename_shape`, geometry, `penpot_create_rect`.
3. Ask the user to look at the design file's history for the two revision bumps
   of F-P4-1.
4. `arch-gate` stays `required: false` until a GitNexus index exists.

## Open Questions

- Where the scratch file comes from (see Next Actions 1).
