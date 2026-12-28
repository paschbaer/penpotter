# Active Context

## Current Focus

`feature/002-penpotter-change-protocol` — the Penpot change protocol: the spike
proves design edits through `get-file` → `update-file` without a browser, a
plugin or the Penpot MCP bridge; the server exposes the first semantic shape
tools on top of it; the file-history (snapshot) RPCs are mapped so a saved
version can be listed, previewed and restored.

## Current State

- `develop` holds the merged P1/P2 work (`b368b69`); the feature branch carries
  the spike commits (`ed6060f`, `59c889a`, `983adab`, `d486506`, `0d58584`,
  `c56399f`, `8067ba6`, …).
- `crates/penpotter-adapter-penpot/src/files.rs`: file model subset
  (`FileRevision`, `pages`, `select_shape`, `find_shape`, `list_shapes`,
  `find_shape_object`, `shape_keys_lines`, `root_frame_id`, `page_with_root`,
  `geometry_line`) and the change builders (`mod_obj_set`, `add_obj`,
  `del_obj`, `rect_object`/`RectBox`, `update_file_body`,
  `new_uuid`/`new_session_id`).
- `change.rs`: the two RPCs an edit needs (`get_file`, `update_file`,
  `send_raw`/`send`).
- `history.rs`: the file-history RPCs — `probe_history_rpcs`, `list_snapshots`
  (`get-file-snapshots`), `inspect_snapshot` (`get-file-snapshot`),
  `restore_snapshot_params`, `restore_snapshot` (`restore-file-snapshot`).
- `spike.rs`: the spike flows (`run`, `create_rect`, `set_attr`, the probe
  modes) and the `penpotter-spike` CLI (subcommands incl. `probe-history`,
  `snapshots`, `snapshot`, `snapshot-params`, `restore-snapshot`, `raw-shape`,
  `rename-shape`, `add-rect`, `set-attr`).
- `geometry.rs`: the box mapping for a move/resize (`shape_box`,
  `geometry_operations`, `geometry_matches`, `box_value`, `mod_obj_set_many`)
  and the stored-geometry convention; not wired into a tool (F-P6-1).
- `args.rs`: shared argument validation (unknown keys rejected, `name` 1..=250)
  for both the RPC tools (`body.rs`) and the semantic tools.
- `shapes.rs`: semantic shape tools — `penpot_list_shapes`, `penpot_get_shape`,
  `penpot_rename_shape`, `penpot_create_rect`; `dispatcher.rs` routes them,
  `response::text_result` wraps a JSON payload.
- Frozen catalog (`test-fixtures/tool-catalog.json`) lists 17 tools:
  `penpotter_info`, 12 RPC tools, 4 shape tools.
- Tests: 212 green, `clippy -D warnings` clean.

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
- File history exists under the *snapshot* names: `get-file-snapshots`
  (`file-id`) lists the saved versions, `get-file-snapshot` (`file-id`, `id`)
  previews one, `restore-file-snapshot` (`file-id`, `id`) restores it (HTTP 204,
  new revision, fresh `vern`); `update-`/`create-`/`delete-`/`lock-`/`unlock-file-snapshot`
  exist as well. `restore-file-version`, `restore-file` and `get-file-versions`
  answer 404.
- 2026-12-28: the design file was restored to its snapshot revn 62
  (`e7772416-37f3-8062-8009-2a99ef2189a0`, the last before the probe's two
  revisions): revn 68 → 69, 4 pages, 2097 shapes, the shape `2e037932-…` is
  named "Text" again — the file is back at the state the probe found. F-P4-1
  is handled.
- Semantic shape tools live (scratch file): `penpot_create_rect` created a
  120×80 rect (`63663bf8-…`, revn 72 → 73, verified), `penpot_rename_shape`
  renamed it and back (revn 73 → 74 and 76 → 77, verified), and
  `penpot_list_shapes` / `penpot_get_shape` answered the compact projections.
- **Geometry is blocked by record-typed validation:** `mod-obj set x` answers
  HTTP 200 and leaves `selrect`/`points` stale; `set selrect` / `set points`
  answer HTTP 500 `assertion` "invalid shape found" — `rect?` is
  `(instance? Rect o)` and points must be `Point` records, which a JSON body
  never produces. `skip-validate` in the body does not bypass it. F-P6-1.

## Recent Decisions

- 2026-12-28: design edits go through the documented RPC change protocol
  (`update-file`), never through the plugin/browser bridge.
- 2026-12-28: every write path ends in a read-back; the semantic tools report
  `verified` plus `revnBefore`/`revnAfter` instead of claiming success.
- 2026-12-28: no tool returns the raw `get-file` answer — the shape tools
  project bounded results (a design file carries thousands of shapes).
- 2026-12-28: scratch file `e7772416-37f3-8062-8009-2ab389d33b24` carries all
  write tests; the design file `275e4692-…` stays read-only.
- 2026-12-28: F-P4-1 closed by restoring the design file from Penpot's history
  (snapshot revn 62) instead of accepting the two probe revisions.

## Next Actions

1. Decide the geometry write path (F-P6-1): transit-encoded `update-file`
   bodies with tagged records, `del-obj` + `add-obj` of the full object, or
   defer geometry.
2. `arch-gate` stays `required: false` until a GitNexus index exists.

## Open Questions

- F-P6-1: which write path for geometry (transit / del + add / defer)? Needs a
  user decision; no geometry tool is in the catalog until then.
