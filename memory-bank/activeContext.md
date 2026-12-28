# Active Context

## Current Focus

`feature/002-penpotter-change-protocol` — the Penpot change protocol: the spike
proves design edits through `get-file` → `update-file` without a browser, a
plugin or the Penpot MCP bridge, and the server now exposes the first semantic
shape tools on top of it.

## Current State

- `develop` holds the merged P1/P2 work (`b368b69`); the feature branch carries
  the spike commits (`ed6060f`, `59c889a`, `983adab`, `d486506`, `0d58584`, …).
- `crates/penpotter-adapter-penpot/src/files.rs`: file model subset
  (`FileRevision`, `pages`, `select_shape`, `find_shape`, `list_shapes`,
  `find_shape_object`, `shape_keys_lines`, `root_frame_id`, `page_with_root`,
  `geometry_line`) and the change builders (`mod_obj_set`, `add_obj`,
  `del_obj`, `rect_object`/`RectBox`, `update_file_body`,
  `new_uuid`/`new_session_id`).
- `change.rs`: the two RPCs an edit needs (`get_file`, `update_file`,
  `send_raw`/`send`); `spike.rs`: the spike flows (`run`, `create_rect`, the
  probe modes) and the `penpotter-spike` CLI.
- `args.rs`: shared argument validation (unknown keys rejected, `name` 1..=250)
  for both the RPC tools (`body.rs`) and the semantic tools.
- `shapes.rs`: semantic shape tools — `penpot_list_shapes`, `penpot_get_shape`,
  `penpot_rename_shape`, `penpot_create_rect`; `dispatcher.rs` routes them,
  `response::text_result` wraps a JSON payload.
- Frozen catalog (`test-fixtures/tool-catalog.json`) now lists 17 tools:\n  `penpotter_info`, 12 RPC tools, 4 shape tools.
- Tests: 203 green (8 new in `tests/shape_tools.rs`), `clippy -D warnings`
  clean.

## Live findings (design.penpot.app, 2026-12-28)

- RPC path prefix `/api/rpc/command/` (`/api/main/` → 404).
- `Accept: application/json` is required; Penpot answers Transit by default.
- Body keys of all 12 adapter RPCs pass Penpot's `params-validation`.
- `get-file` answers `data.pagesIndex` (camelCase) with the page objects and
  `data.pages` as an array of page ids; shapes are camelCase (`frameId`,
  `parentId`, `pageId`, `transformInverse`); a page's root frame carries the
  nil UUID (`00000000-…-000000000000`).
- `mod-obj` `set` on `name` applies (revn 63 → 64), verified by read-back.
- `add-obj` needs `x`/`y`/`width`/`height` and `selrect` (plus `points`,
  `transform`, `transform-inverse`, `frame-id`, `parent-id`). On the scratch
  file a complete rectangle is created (revn 68 → 69), read back with the sent
  geometry and listed by the root frame; `del-obj` (`id`, `page-id`) removes it
  again (revn → 70).
- **A page id that does not exist is no safety net:** the complete candidate
  answered HTTP 200 and bumped the design file's revn 65 → 67 without leaving
  a visible shape (F-P4-1). Write probes go to a scratch file only.

## Recent Decisions

- 2026-12-28: design edits go through the documented RPC change protocol
  (`update-file`), never through the plugin/browser bridge.
- 2026-12-28: every write path ends in a read-back; the semantic tools report
  `verified` plus `revnBefore`/`revnAfter` instead of claiming success.
- 2026-12-28: no tool returns the raw `get-file` answer — the shape tools
  project bounded results (a design file carries thousands of shapes).
- 2026-12-28: scratch file `e7772416-37f3-8062-8009-2ab389d33b24` carries all
  write tests; the design file `275e4692-…` stays read-only.

## Next Actions

1. Validate the semantic shape tools live (the coverage is fake-transport
   only): a spike subcommand or an MCP client call against the scratch file.
2. Build the geometry tool (`x`/`y`/`width`/`height`): first verify live how a
   `mod-obj` set on the box affects `selrect` and `transform`.
3. F-P4-1 item 1 is still open: the user's decision on the two revision bumps
   of the design file (restore a version from Penpot's history or accept).
4. `arch-gate` stays `required: false` until a GitNexus index exists.

## Open Questions

- Whether the user wants the two revisions of F-P4-1 restored from Penpot's
  file history.
