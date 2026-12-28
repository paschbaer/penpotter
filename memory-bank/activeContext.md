# Active Context

## Current Focus

`feature/002-penpotter-change-protocol` — the spike that proves design edits
through the Penpot REST change protocol (`get-file` → `update-file`) without a
browser, a plugin or the Penpot MCP bridge. Both change types are proven live
and verified by read-back: `mod-obj` (rename) and `add-obj`/`del-obj` (create
and remove a rectangle).

## Current State

- `develop` holds the merged P1/P2 work (`b368b69`); the feature branch carries
  the spike commits (`ed6060f`, `59c889a`, `983adab`, …).
- `crates/penpotter-adapter-penpot/src/files.rs`: file model subset
  (`FileRevision`, `pages`, `select_shape`, `find_shape`, `list_shapes`,
  `find_shape_object`, `shape_keys_lines`, `root_frame_id`,
  `first_page_with_root`, `geometry_line`) and the change builders
  (`mod_obj_set`, `add_obj`, `del_obj`, `rect_object`/`RectBox`,
  `update_file_body`, `new_uuid`/`new_session_id`).
- `crates/penpotter-adapter-penpot/src/spike.rs`: read → change → read-back
  flow with a verdict line, `probe_add_obj` (candidate `add-obj` changes) and
  `create_rect` (`add-obj` → read back → `del-obj` → read back).
- `penpotter-spike` CLI (positional subcommands, so a sandbox network allowlist
  can cover `program` + `subcommand`): `probe`, `probe-rpcs`,
  `probe-shapes [file-id]`, `inspect <id>`, `shapes <id>`, `read <id>`,
  `create-rect <id>`, `rename <id> <name>`.
- Tests: 195 green (7 new in `tests/create_rect.rs`), `clippy -D warnings`
  clean.

## Live findings (design.penpot.app, 2026-12-28)

- RPC path prefix `/api/rpc/command/` (`/api/main/` → 404).
- `Accept: application/json` is required; Penpot answers Transit by default.
- Body keys of all 12 adapter RPCs pass Penpot's `params-validation`
  (`probe-shapes`), so F-P2-1 is settled.
- `get-file` answers `data.pagesIndex` (camelCase) with the page objects and
  `data.pages` as an array of page ids; shapes are camelCase (`frameId`,
  `parentId`, `pageId`, `transformInverse`, `constraintsH`/`constraintsV`).
  A page's root frame carries the nil UUID (`00000000-…-000000000000`).
- `mod-obj` `set` on `name` applies (revn 63 → 64), verified by read-back.
- `add-obj` needs `x`/`y`/`width`/`height` and `selrect` (plus `points`,
  `transform`, `transform-inverse`, `frame-id`, `parent-id`). On the scratch
  file a complete rectangle is really created: revn 68 → 69, the shape appears
  with the sent geometry and the root frame lists its id. `del-obj` (`id`,
  `page-id`) removes it again (revn → 70).
- **A page id that does not exist is no safety net:** the complete candidate
  answered HTTP 200 and bumped the design file's revn 65 → 67 without leaving
  a visible shape (F-P4-1). Write probes go to a scratch file only.

## Recent Decisions

- 2026-12-28: design edits go through the documented RPC change protocol
  (`update-file`), never through the plugin/browser bridge.
- 2026-12-28: the spike touches one attribute of one shape and verifies by
  reading the file again; every write path ends in a read-back verdict.
- 2026-12-28: `penpotter-spike` keeps positional subcommands (the sandbox
  network allowlist matches `program` + first non-dash token).
- 2026-12-28: scratch file `e7772416-37f3-8062-8009-2ab389d33b24` carries all
  write tests; the design file `275e4692-…` stays read-only.

## Next Actions

1. Build the semantic tool layer with compact outputs (never the raw shape
   list): `penpot_list_shapes`, `penpot_get_shape`, `penpot_rename_shape`,
   geometry, `penpot_create_rect`.
2. F-P4-1 item 1 is still open: the user's decision on the two revision bumps
   of the design file (restore a version from Penpot's history or accept).
3. `arch-gate` stays `required: false` until a GitNexus index exists.

## Open Questions

- Whether the user wants the two revisions of F-P4-1 restored from Penpot's
  file history.
