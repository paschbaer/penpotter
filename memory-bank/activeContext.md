# Active Context

## Current Focus

`develop` — the Penpot change protocol: the spike
proves design edits through `get-file` → `update-file` without a browser, a
plugin or the Penpot MCP bridge; the server exposes six semantic shape tools on
top of it (reads, rename, create rect, geometry, delete) and the library reader
`penpot_list_library` (colors, typographies, components, token sets);
`penpot_get_shape` answers an opt-in detail (`include`: text, fills, component);
the file-history (snapshot) RPCs are mapped so a saved version can be listed,
previewed and restored.

## Current State

- `develop` holds the merged P1/P2, P3 and shape-tool work, including the sixth
  shape tool `penpot_delete_shape` (`feature/005-delete-shape-tool` merged
  fast-forward 2026-12-29, branch deleted) and the shape detail + library reader
  (`feature/shape-detail-library` merged fast-forward 2026-12-29 to `82e9090`,
  branch deleted; release build green on `develop`).
- `develop` at `49fb808`: `feature/007-write-tools` (358e1a5) and
  `feature/structure-edge-cases` (49fb808) merged fast-forward 2026-12-31
  (both branches deleted); 39 tools, workspace tests green (53 suites),
  clippy clean, release binaries rebuilt (2026-12-31, workspace). Not
  deployed to `D:\Tools\penpotter`.
- `crates/penpotter-adapter-penpot/src/files.rs`: the pure file-model reader
  (`FileRevision`, `pages`, `select_shape`, `find_shape`, `list_shapes`,
  `find_shape_object`, `root_frame_id`, `page_with_root`, `find_page`,
  `descendant_ids`, `geometry_line`, library readers); the change builders
  moved to `changes.rs` (`mod_obj_set`, `add_obj`, `add_obj_in_parent`,
  `del_obj`, the page changes, `update_file_body`, `new_uuid`/`new_session_id`)
  and the key inventories to `diagnostics.rs`, both re-exported through
  `files`; the `add-obj` object maps live in `objects.rs`.
- `change.rs`: the two RPCs an edit needs (`get_file`, `update_file`,
  `update_file_transit`, `get_file_transit`, `send_raw`/`send`).
- `transit.rs`: the minimal Transit-JSON encoder of the change protocol —
  keywords (`~:name`), UUIDs (`~u<uuid>`), tagged records (`~#rect`, `~#point`),
  maps in the `["^ ", k, v, …]` form, the geometry records and the Transit
  `update-file` body.
- `geometry.rs`: box mapping and verification (`shape_box`, `geometry_matches`,
  `mod_obj_set_many`, `transit_geometry_change`).
- `history.rs`: the file-history RPCs — `probe_history_rpcs`, `list_snapshots`
  (`get-file-snapshots`), `inspect_snapshot` (`get-file-snapshot`),
  `restore_snapshot_params`, `restore_snapshot` (`restore-file-snapshot`).
- `probes.rs`: the probe modes and shared write diagnostics (`probe`,
  `probe_rpcs`, `probe_shapes`, `transit_tags`, `transit_probe`,
  `reg_objects_probe`, `set_attr`, `probe_history_rpcs`); the per-area probes
  live in `probes/changes.rs` (`probe_add_obj`, `probe_changes`),
  `probes/media.rs` (`probe_media_rpcs`) and `probes/samples.rs`
  (`sample_shapes`), re-exported through `probes`; `spike.rs` keeps the spike
  flows (`run`, `list_shapes`, `create_rect`, `inspect_file`) and the
  `penpotter-spike` CLI.
- `args.rs`: shared argument validation (unknown keys rejected, `name` 1..=250)
  for both the RPC tools (`body.rs`) and the semantic tools.
- `shapes.rs`: semantic shape tools — `penpot_list_shapes`, `penpot_get_shape`,
  `penpot_rename_shape`, `penpot_create_rect`, `penpot_set_shape_geometry`,
  `penpot_delete_shape` (one `del-obj`, root frame refused, containers only
  with `recursive: true`); `dispatcher.rs` routes them, `response::text_result`
  wraps a JSON payload.
- `objects.rs`: `RectBox`, `rect_object`, `frame_object` — the `add-obj` object
  maps (re-exported through `files` so existing paths keep working).
- `transport.rs` / `reqwest_transport.rs`: a request carries a body encoding
  (`application/json` or `application/transit+json`) and an `Accept` media type;
  the answer is requested as JSON.
- `detail.rs` (merged into `develop`): the opt-in
  shape detail — `ShapeDetail` (Text, Fills, Component), `parse_include`,
  `detail_fields`; the text projection joins the paragraph texts, counts the
  paragraphs, bounds the text at 2000 characters (`textTruncated`) and carries
  the typography of the first paragraph; `fills` adds `fills` + `strokes`,
  `component` the five instance flags; a missing datum is `null`.
- `library.rs` (merged into `develop`):
  `penpot_list_library` — `TOOL_NAMES`, `is_tool`, `call`, sections `colors`,
  `typographies`, `components`, `tokens` (`tokensStatus` + one `{type, set,
  count}` line per token set, never the values), each `{count, returned,
  truncated, items}` bounded by `limit` (default 50, max 200); `files.rs`
  gained the pure readers `library_entries`, `token_sets` (`TokenSet`),
  `tokens_status`; `dispatcher.rs` routes both composite modules through one
  `dispatch_composite`.
- `args.rs`: `optional_string_list` (JSON array of non-empty strings, empty
  array and `null` count as absent) for both `include` selectors.
- Frozen catalog (`test-fixtures/tool-catalog.json`) lists 20 tools:
  `penpotter_info`, 12 RPC tools, 6 shape tools, 1 library tool.
- Tests: 261 green, `clippy -D warnings` clean.

## Write tools (feature/007-write-tools, 2026-12-30)

- `feature/tool-discoverability` was committed as `0bc2af3`; the new branch
  `feature/007-write-tools` starts there.
- `registry.rs` is the composite module list (shapes, library, text, pages,
  shape_types, properties, structure, attrs, snapshot); `dispatcher.rs` walks
  it instead of branching per module. `registry::tool_names()` is the tested
  source for the catalog/known-tool guards.
- 14 new write tools (catalog 34 tools): text (`penpot_set_shape_text`,
  `penpot_create_text`, `penpot_set_shape_typography`), pages
  (`penpot_create_page`, `penpot_rename_page`, `penpot_delete_page`,
  `penpot_duplicate_page`), shape types (`penpot_create_frame`,
  `penpot_create_ellipse`), properties (`penpot_set_shape_fills`,
  `penpot_set_shape_properties`), structure (`penpot_duplicate_shape`),
  history (`penpot_restore_snapshot`), generic (`penpot_set_shape_attr`).
- Supporting modules: `content.rs` (pure content tree, paragraphs, typography),
  `edit.rs` (one read → change → read-back session), `place.rs` (page/frame
  target resolution, shared with `penpot_create_rect`), `pages.rs`,
  `shape_types.rs`, `properties.rs`, `structure.rs`, `attrs.rs`, `snapshot.rs`,
  `text.rs`; `files.rs` gained `add_page`/`mod_page`/`del_page` and the public
  `page_objects`; `objects.rs` gained `ellipse_object`.
- Deferred and tracked as F-WT-1..7 in `remaining-work-plan.md`: path, image,
  group creation, rotation, reparent/z-order, subtree clone, and the live
  verification of every new payload (no network in the session).
- Review round 1 (Review Agent sub-45d70199, 2026-12-30): 0 high/critical,
  3 medium (R1 clone root-frame remap, R2 per-paragraph typography carry-over,
  R3 INSTRUCTIONS overclaim) and low/info findings. R1–R10 fixed with tests:
  cloned top-level objects point at the new page's nil-uuid root frame, a
  parent cycle is refused, `penpot_set_shape_text` carries each paragraph's
  typography (a new line takes the last style), the root frame is refused by
  `penpot_duplicate_shape`/`penpot_set_shape_attr`/`penpot_set_shape_fills`/
  `penpot_set_shape_properties` via `place::refuse_root_frame`, `shapes` is a
  reserved attribute, `penpot_delete_page` reports the filtered shape count,
  the unused module `is_tool` predicates are gone and the INSTRUCTIONS,
  catalog and README wording is scoped. R11 tracked as F-WT-8 (`files.rs`
  over the LOC budget), R12 part-fixed (object-array sample), R13 fixed.
- Review round 2 (Review Agent sub-9085f981, 2026-12-30): 0 high/critical,
  findings R2-1..R2-5 (all low/info) fixed — memory-bank line endings and the
  glued F-WT-8 row, `attrs::is_tool` removed, the root-frame refusal pinned for
  both property tools, the reserved-attribute message reworded.
- Independent review (Review Agent sub-759d13d7, 2026-12-30): 0 high/critical,
  1 medium (V1 parents-first ordering unpinned) and 5 low + 1 info findings;
  V1–V7 fixed in a third commit — child-before-parent fixture in page_tools,
  README Pages wording, registry order matches the catalog,
  `library::is_tool`/`shapes::is_tool` removed, `json_eq::json_equal` shared by
  attrs and properties, `place::refuse_root_frame` resolves the root through
  `files::root_frame_id`, page clone errors go through `args.invalid`; V8
  accepted (unreachable ToolNotFound arms follow the existing convention).

## Live findings (design.penpot.app, 2026-12-28)

- RPC path prefix `/api/rpc/command/`; the legacy command route is
  `/api/main/methods/<rpc>` (Penpot `app/rpc.clj`), not `/api/main/<rpc>`.
- Penpot's command routes run `sec/client-header-check` (403 without an
  `x-client` header when the flag `client-header-check-middleware` is on);
  the transport sends `x-client: penpotter`.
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
- **Record-typed geometry needs Transit:** a JSON `mod-obj set` of `selrect` or
  `points` answers HTTP 500 `assertion` "invalid shape found" (`rect?` is
  `(instance? Rect o)`, points are `Point` records); the scalars
  `x`/`y`/`width`/`height` alone are accepted and leave `selrect`/`points`
  stale. Penpot's Transit tags are short names — `rect`, `point`, `shape`,
  `matrix` (listed by `penpotter-spike transit-tags`); class-name tags decode to
  a `TaggedValue` and fail. A Transit body with `~#rect`/`~#point` is accepted
  (HTTP 200) and the read-back matches (revn 79 → 83, `verified: true`).

## Live verification of the write tools (design.penpot.app, 2026-12-30)

- Instance: the 34-tool debug build (`target/debug/penpotter-mcp-server.exe`),
  started over stdio and over HTTP on `127.0.0.1:3005` (3004 is the deployed
  instance `D:\Tools\penpotter`, an older build). Target: the scratch file
  `e7772416-37f3-8062-8009-2ab389d33b24` (revn 100 → 141, restored to snapshot
  `48990264-9594-81a5-8009-2d5444938751` afterwards: 2099 shapes, 4 pages).
- `tools/list` answers 34 tools and the `initialize` instructions name the new
  write surface; `penpotter_info` and `penpot_get_teams` answer live.
- Verified live with `verified: true`: `penpot_create_frame`,
  `penpot_create_text`, `penpot_set_shape_text`, `penpot_set_shape_typography`,
  `penpot_create_page`, `penpot_rename_page`, `penpot_duplicate_page` (2 shapes
  cloned), `penpot_delete_page` (recursive), `penpot_duplicate_shape`,
  `penpot_set_shape_properties` (opacity/hidden/locked), `penpot_set_shape_attr`
  (blendMode), `penpot_restore_snapshot`, `penpot_set_shape_fills` (fills
  `fillColor`/`fillOpacity`; strokes `strokeColor`/`strokeWidth`/`strokeOpacity`).
- Defect 1 (fixed): `penpot_create_ellipse` sent `type: ellipse`; Penpot's shape
  schema has no `ellipse` branch (the malli `explain` lists `bool, circle,
  frame, group, image, path, rect, svg-raw, text`) and answered
  `params-validation (invalid params for update-file (obj))`. The stored type of
  an ellipse is `circle`; `objects.rs`, `shape_types.rs` and the catalog
  description now send `circle`, live re-run verified (revn 131 → 132).
- Defect 2 (fixed): `penpot_set_shape_fills` reported `verified: false` when the
  caller sent the kebab-case alias `fill-color` (Penpot accepted it and stored
  `fillColor`). The read-back compares both sides in the stored camelCase form
  (`properties::stored_form`), pinned by
  `set_shape_fills_verifies_a_kebab_case_alias_of_a_stored_camel_case_map`.
- Limitation (F-WT-9): a stroke map that names `strokeAlignment` is refused by
  Penpot with `assertion (invalid shape found …)` — the alignment is a keyword
  that only a Transit-encoded body carries.
- Penpot's validation answer carries a malli `explain` that the tool error drops
  (F-WT-10); the probe had to print the raw answer body to read it.

## Recent Decisions

- 2026-12-29: shape detail and library metadata are opt-in (option A + C of
  the chat analysis): `penpot_get_shape` stays compact unless `include` names
  the detail, `penpot_list_library` is a separate read tool — `penpot_list_shapes`
  stays cheap. Token values never leave the file; missing file sections
  (`data.typographies` is absent in the sampled files) are empty sections, not
  errors.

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
- 2026-12-28: F-P6-1 resolved with option (a) — geometry writes are
  Transit-encoded `update-file` bodies; `penpot_set_shape_geometry` supports
  unrotated leaf shapes only (rotated shapes and containers are rejected).

## Review outcome (2026-12-28, independent Review Agent)

VERDICT: APPROVED — 0 unresolved HIGH/CRITICAL findings. Ten findings were
raised: the five documentation/metadata ones were fixed before the merge
(F-P7-6 README flag-style CLI, F-P7-7 `geometry.rs` header, F-P7-8 memory-bank
contradictions, F-P7-9 merged doc comment, F-P7-10 placeholder test) and the
five technical ones were fixed in a guidance workflow (2026-12-28) and merged
into `develop` (fast-forward, branch deleted); they are listed in the Handled table of
`remaining-work-plan.md`: F-P7-1 cross-page frame in `penpot_create_rect`,
F-P7-2 malformed `get-file` mapped to `invalid_arguments`, F-P7-3 drift guard
skipped the shape tools, F-P7-4 `transit::string` unused / `uuid` unvalidated,
F-P7-5 geometry schema admitted a no-op call.

## Open Follow-Ups (Findings Lifecycle, recorded 2026-12-29)

- **F-SDL-1 (low, open):** `penpot_list_library` returns `data.tokensStatus`
  verbatim and unbounded — trigger: next live run that reads a file carrying
  `tokensStatus`; accepted for now (small blob, transport cap 8 MiB).
- **F-SDL-2 (low, open):** `penpot_get_shape include:["fills"]` returns
  `fills`/`strokes` as stored without a per-array cap — trigger: a shape with an
  inline image fill; accepted for now ("as stored" contract, transport cap).
- **F-SDL-3 (info, open):** the five component-instance flag names and the live
  `tokensLib`/`tokensStatus` layouts are unverified (no network in the
  2026-12-29 session) — trigger: next live Penpot run against a file with a
  component and token sets.
  Details in `remaining-work-plan.md`; the 2026-12-29 review findings F1–F19
  were triaged there and in the session's review record.

## Write tools round 2 (feature/007-write-tools, 2026-12-30)

- Five more tools on the composite registry (catalog 34 -> 39):
  `penpot_create_path` (content string, caller's box), `penpot_create_group`
  (group add-obj + Transit reparent), `penpot_create_image` (multipart
  `upload-file-media-object` + rect with `fill-image`), `penpot_move_shape`
  (reparent + `index`), `penpot_set_shape_rotation` (Transit rotation +
  `~#matrix`/`~#point`/`~#rect` geometry about the box centre).
- `penpot_duplicate_shape` clones the whole subtree (flat `add-obj` into the
  frame, then one Transit change set rebuilds the nesting);
  `penpot_set_shape_fills` sends a Transit body when a stroke names a
  keyword-typed enum (`strokeAlignment`, `strokeStyle`; the key list was
  corrected to Penpot's schema in round 3 — `stroke-caps` does not exist,
  `stroke-cap-start`/`stroke-cap-end` do);
  `response::penpot_message` appends a bounded (400 chars) `explain` excerpt.
- `PenpotHttp::post_raw` (default `Unavailable`, implemented by
  `ReqwestTransport` with a hand-built multipart body) is the only port change;
  new module `media.rs` (base64 decoder, multipart body, upload, tool).
- Live run 2026-12-30 on the scratch file (snapshot restored afterwards):
  every tool answered `verified: true`; findings baked into the code — a
  reparent change needs a Transit body with `~u` codes for `parent-id`,
  `frame-id` and the `shapes` lists (a JSON string is not a UUID to Penpot's
  validator), the image fill's `width`/`height` must be integers, and a
  cloned subtree must be added flat before it is nested (Penpot validates
  referential integrity after every change). Penpot's `mov-objects` change is
  accepted but does not reparent in this deployment.
- Diagnostics added to `probes.rs` (`sample_shapes`, `probe_changes`,
  `probe_media_rpcs`) and the spike (`samples`, `probe-changes`, `probe-media`,
  `tool <name> <args-json>` dispatching any MCP tool).
- Independent review (Review Agent sub-7ffc631b, 2026-12-30): 3 high, 7 medium
  and 10 low/info findings; all high/medium fixed with tests — `transform-inverse`
  kebab keyword in the rotation change, subtree clone under an external group
  parent (group list + reachability in the verification), `~u` codes for
  id-valued strings in the Transit `value()` (fill image id), multipart
  header validation (name/mime) and a pre-decode size bound, the nested-parent
  group frameId, the move container check, the leaf-only rotation guard, the
  dead probe arm removed, README wording; lows fixed (dead code removed, test
  renamed, encoding tests for the pure helpers, docs) and R15 tracked as
  F-WT-12. Live re-check of the rotation after the keyword fix: verified.
- Open follow-up: F-WT-11 (visual confirmation of the rotation convention);
  F-WT-1..6, F-WT-9, F-WT-10 handled; F-WT-8 (`files.rs` LOC) stays.

## Write tools round 3 (feature/007-write-tools, 2026-12-31)

- **Reparenting is one Transit `mov-objects` change.** The live malli schema
  named it (`parent-id`, `shapes`, optional `index`); a JSON form is accepted
  with no effect, the Transit form (`~:mov-objects`, `~u` codes) reparents and
  reorders, also into a group. `penpot_move_shape` and `penpot_create_group`
  use `transit::mov_objects_change`; `penpot_create_group` adds the group with
  an `add-obj` carrying `parent-id`/`frame-id`.
- **Subtree clone in ONE `update-file` call.** `add-obj` stores the change's
  `parent-id`/`frame-id` (overriding the object's `parentId`) and appends the
  id to that parent's `shapes` list; the earlier two-call sequence (flat adds +
  nesting fix-up) is gone. `penpot_duplicate_shape` emits the copies
  parents-first with final ids/parents/shape lists and reports
  `updateCalls: 1`.
- **Rotation convention corrected (F-WT-11).** Read from Penpot's own
  `apply-transform` / `calculate-selrect` / `calculate-transform`: the stored
  `transform` is the relative rotation matrix (`e = f = 0`), `selrect` is the
  shape's own unrotated box around the same centre, `points` are the rotated
  corners, `rotation` is normalized to `[0, 360)`. `geometry.rs` + tests
  updated; live round-trip verified and `penpot_set_shape_geometry` still
  refuses the rotated shape.
- **Keyword-typed fill/stroke enums (F-WT-12).** The live malli `explain` of
  the closed `StrokeAttrs`/`FillAttrs` maps named every keyword field and its
  allowed set (`stroke-alignment`, `stroke-style`, `stroke-cap-start`,
  `stroke-cap-end`, gradient `type`); `transit::KEYWORD_ATTRS` +
  `validate_keyword_values` encode them as Transit keywords and refuse invalid
  values locally before any request.
- **File budget (F-WT-8).** `files.rs` 530 → 319 and `probes.rs` 598 → 322
  non-comment LOC; new modules `changes.rs` (102), `diagnostics.rs` (142),
  `probes/changes.rs` (174), `probes/media.rs` (21), `probes/samples.rs` (86);
  new test files `fill_keywords.rs` (181), `move_shape.rs` (130),
  `group_verification.rs` (107) so the touched test files stay under 501 as well.
- Independent review (Review Agent sub-a25e6f1e, 2026-12-31): 0
  high/critical; 5 low and 7 info findings, all fixed in the same round —
  `probe_changes` no longer sends the obsolete JSON `mov-objects` candidates,
  the rotation answer reports the normalized angle, the dead
  `transit::mod_obj_set_transit` was removed, an out-of-range `index` is
  refused locally, negative tests pin the new old-parent verification
  branches (and the mocks now fail loudly on an unknown parent), the
  `files ↔ diagnostics` re-export cycle was broken (call sites use
  `diagnostics::`), `add_obj`/`add_obj_in_parent` share one builder, the
  `frameId` fallback chain is restored, the rotation test decodes the Transit
  operations structurally, and the new tests moved into their own files
  (`fill_keywords.rs`, `move_shape.rs`, `group_verification.rs`; the shared
  stateful mock is `support::structure_state`, used by `structure_attrs.rs`,
  while the two new files carry inline responders to inject a stale
  old-parent list). Review follow-ups that remain open: none.
- Live run 2026-12-31 on the scratch file `e7772416-…` (snapshot
  `48990264-…` restored afterwards, revn 195, 2099 shapes): move, group,
  subtree clone (group and leaf-in-group), rotation, stroke enums and gradient
  fill all `verified: true`; invalid enum refused locally. A Penpot MCP plugin
  session was not connected, so the rotation convention is proven from
  Penpot's source plus the read-back, not from a canvas screenshot.

## Component boundaries (feature/structure-edge-cases, 2026-12-31)

- Built a component in the scratch file through the change protocol
  (`add-component`, `mod-obj` sets of `component-root`/`component-id`/
  `component-file`/`main-instance`, then one `add-obj` for the copy root and one
  for its child) to exercise the component boundaries of `penpot_move_shape`,
  `penpot_duplicate_shape` and `penpot_create_group`.
- Live-proven 2026-12-31: frame-in-frame move, instance root moved between
  plain frames, plain shape moved into a component main, component main moved
  into a frame and a cloned instance all `verified: true`; a move into a copy,
  out of a copy and a copy under its own main are silent no-ops
  (`valid-move?`), and duplicating a component main answers HTTP 400
  `referential-integrity`.
- Code: `structure::in_component_copy` + `component_nesting_loop`; local
  refusals in `move_shape` (copy boundary, nesting loop), `create_group`
  (shared parent inside a copy) and `duplicate_shape` (component main);
  `clone_subtree` detaches non-head copies (`componentId`, `componentFile`,
  `componentRoot`, `mainInstance`, `remoteSynced`, `shapeRef`, `touched`) and
  keeps the component link per shape (an instance head, or a shape under one in
  the copied subtree); a subtree that contains a component main is refused.
  Tests in `tests/move_shape.rs`, `tests/group_verification.rs`,
  `tests/structure_attrs.rs`, `tests/duplicate_component.rs`.
- Merged into `develop` fast-forward 2026-12-31 (`49fb808`, branch deleted).
- Open follow-up: F-WT-13 (duplicate-main creates a new component in Penpot's
  UI — not supported, refused locally).
- Scratch file restored to snapshot `48990264-…` (revn 216, 2099 shapes).

## Next Actions
0. `feature/007-write-tools` (`358e1a5`) and `feature/structure-edge-cases`
   (`49fb808`) were merged into `develop` fast-forward (2026-12-31, branches
   deleted) and the release binaries were rebuilt. `develop` is local only
   (not pushed); swapping the deployed binary in `D:\Tools\penpotter` is
   pending — ask the operator.
1. Optional: a visual check of a rotated shape in the Penpot canvas when a
   Penpot MCP plugin session (or the operator) is available — the stored
   geometry already matches Penpot's own rotation pipeline.
2. `arch-gate` stays `required: false` until a GitNexus index exists.

## Open Questions

None — F-P6-1 is resolved; the scratch shape is back at its original box
(x 40, 120×80, scratch revn 83).
