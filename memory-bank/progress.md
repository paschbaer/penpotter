# Progress

## Overall Status

**Phase:** P3 change protocol — **merged into `develop`** (2026-12-28).
`mod-obj` and `add-obj`/`del-obj` are proven live end to end, the six semantic
shape tools (`penpot_list_shapes`, `penpot_get_shape`, `penpot_rename_shape`,
`penpot_create_rect`, `penpot_set_shape_geometry`, `penpot_delete_shape`) are
live verified on the scratch file, and the file-history RPCs restore a saved
version (design file restored to snapshot revn 62). Geometry writes go over
Transit-encoded `update-file` bodies with the short record tags `rect`/`point`
(F-P6-1 resolved). The five review follow-ups F-P7-1 … F-P7-5 were handled in a
guidance workflow and merged into `develop` (fast-forward, branch deleted); the
independent review's three MEDIUM findings were fixed in a follow-up commit;
`penpot_delete_shape` (`feature/005-delete-shape-tool`) was merged into `develop`
fast-forward on 2026-12-29 (branch deleted). `feature/shape-detail-library` — the
opt-in shape detail (`penpot_get_shape` `include`) and the library reader
`penpot_list_library` — was merged into `develop` fast-forward on 2026-12-29 as
well (branch deleted): 20 catalog entries, 261 tests green, clippy clean, release
build green (`target/release/penpotter-mcp-server.exe`).
`feature/007-write-tools` — the 39-tool surface (rounds 1-3: text, pages,
shape types, media, properties, structure, snapshot, attributes) — was
merged into `develop` fast-forward on 2026-12-31 to `358e1a5` (branch
deleted): workspace tests green (52 suites), clippy clean, release build
green (`target/release/{penpotter-mcp-server,penpotter-spike,catalog-dump}.exe`).

## Completed

- [x] Component boundaries on `feature/structure-edge-cases` (2026-12-31;
      merged into `develop` fast-forward 2026-12-31, `49fb808`, branch deleted;
      release binaries rebuilt):
      a component (main, copy, child) built in the scratch file through the
      change protocol proved that frame-in-frame, instance moves, plain shapes
      into a main, the main into a frame and a cloned instance all verify,
      while moves across a component copy boundary and a copy under its own
      main are silent no-ops of Penpot (`valid-move?`) and duplicating a
      component main fails with a bare `referential-integrity`; the tools now
      refuse those locally before any write (`move_shape`, `create_group`,
      `duplicate_shape`), and `clone_subtree` detaches non-head copies while
      keeping the link on an instance head (per-shape rule: a copy stays linked
      when it is a component head or sits under one in the copied subtree, like
      Penpot's `duplicating-component?`). Scratch snapshot restored
      (revn 216, 2099 shapes). F-WT-13 opened (duplicate-main creates a new
      component in Penpot's UI).
- [x] Write tools round 3 on `feature/007-write-tools` (2026-12-31):
      `penpot_move_shape` and `penpot_create_group` use one Transit-encoded
      `mov-objects` change; `penpot_duplicate_shape` clones a subtree in one
      `update-file` call (`updateCalls: 1`); the rotation geometry follows
      Penpot's own transform pipeline (relative matrix, own box as `selrect`,
      normalized angle); the keyword-typed fill/stroke enums of Penpot's closed
      schema are validated locally and sent as Transit keywords. `files.rs`
      split into `changes.rs` / `diagnostics.rs`, `probes.rs` into
      `probes/{changes,media,samples}.rs` (all under the 400-LOC mark). F-WT-8,
      F-WT-11, F-WT-12 handled; live-verified on the scratch file (snapshot
      restored). Tests green, clippy clean. Independent review (sub-a25e6f1e):
  0 high/critical, 5 low + 7 info findings — all fixed (probe candidates,
  normalized rotation answer, dead helper removed, index bounds check,
  negative verification tests, module cycle broken, shared add-obj builder,
  frameId fallback, structural rotation assertions).
- [x] Write tools round 2 on `feature/007-write-tools` (2026-12-30):
      `penpot_create_path`, `penpot_create_group`, `penpot_create_image`
      (multipart `upload-file-media-object` through the new
      `PenpotHttp::post_raw`), `penpot_move_shape`,
      `penpot_set_shape_rotation`; subtree clone in
      `penpot_duplicate_shape`; stroke alignment through a Transit body;
      bounded malli `explain` excerpt in upstream errors. Catalog 34 -> 39,
      tests green, clippy clean; live-verified on the scratch file
      (snapshot restored). Deferred: F-WT-11 (visual rotation check).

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
- [x] End-to-end `add-obj` on the scratch file `e7772416-…`: `create-rect`
      adds a 120×80 rectangle to the page's root frame, reads it back
      (geometry and parent frame list verified), removes it with `del-obj` and
      reads back that it is gone (revn 68 → 70, repeated 70 → 72).
      `files::rect_object`, `files::del_obj`, `files::root_frame_id`,
      `files::first_page_with_root`, `spike::create_rect`, 7 tests.
- [x] Semantic shape tools: `shapes.rs` (`penpot_list_shapes`,
      `penpot_get_shape`, `penpot_rename_shape`, `penpot_create_rect`) with
      compact projections and read-back verification, `args.rs` (shared
      argument validation, `body.rs` refactored onto it), `change.rs` (the
      `get-file`/`update-file` session moved out of the spike), 4 new catalog
      entries (17 tools then; 18 with `penpot_set_shape_geometry`), 8 tests in
      `tests/shape_tools.rs`.
- [x] File history and F-P4-1: `history.rs` (`probe_history_rpcs`,
      `list_snapshots`, `inspect_snapshot`, `restore_snapshot_params`,
      `restore_snapshot`), 5 new spike subcommands (`probe-history`,
      `snapshots`, `snapshot`, `snapshot-params`, `restore-snapshot`), 8 tests
      in `tests/history_protocol.rs`. Live: the design file `275e4692-…` was
      restored to snapshot revn 62 (`e7772416-37f3-8062-8009-2a99ef2189a0`):
      HTTP 204, revn 68 → 69, 4 pages / 2097 shapes, shape `2e037932-…` named
      "Text".
- [x] Live validation of the semantic shape tools on the scratch file:
      `add-rect` (`penpot_create_rect`) created `63663bf8-…` (revn 72 → 73,
      `verified: true`), `rename-shape` (`penpot_rename_shape`) renamed it and
      back (revn 73 → 74, 76 → 77), `list-shapes`/`get-shape` answered the
      compact projections. New spike subcommands `raw-shape`, `rename-shape`,
      `add-rect`, `set-attr`; new module `geometry.rs` (box mapping, not wired
      into a tool).
- [x] Live geometry experiments (F-P6-1): `mod-obj set x` accepted (revn 75)
      with `selrect`/`points` left stale; `set selrect` / `set points`
      rejected (HTTP 500 `assertion` "invalid shape found", `rect?` is
      `instance? Rect`, points are `Point` records); `skip-validate` in the
      body does not bypass it. The scratch shape was restored to its original
      box (x 40, revn 77, name "penpot rect").
- [x] Geometry writes over Transit (F-P6-1, option (a)): `transit.rs` encodes
      the change (`~#rect`, `~#point`, keyword keys, `~u` uuids), the transport
      carries a body encoding and an `Accept` per request, `change.rs` adds
      `update_file_transit`, `geometry.rs` the transit change builder
      (`transit_geometry_change`). `penpotter-spike transit-tags` lists the
      tags the deployment writes (`rect`, `point`, `shape`, `matrix`, …).
      New tool `penpot_set_shape_geometry` (18 catalog entries); the probe and
      diagnostic functions moved from `spike.rs` to `probes.rs`. Live on the
      scratch shape `63663bf8-…`: `set-geometry x=70`, `x=40`,
      `width=150`/`120` each answered HTTP 200 (revn 79 → 83) with
      `verified: true`; the shape is back at x 40 / 120×80. 6 tests in
      `tests/transit_geometry.rs`.

## In Progress

None.

## Planned

- [ ] Team operations (invitations, members, `update-team`).
- [ ] Re-enable `arch-gate` once the workspace is GitNexus-indexed.

## Known Issues

- `gitnexus-reindex` failed in the P1 completion gate; no index for this
  workspace yet.
- Connecting to a closed loopback port is reported as a timeout on this
  machine (the firewall drops instead of refusing).
- F-P4-1: the `add-obj` probe bumped the design file's revn 65 → 67; the
  file was restored from Penpot's history to snapshot revn 62 (revn 69, 4
  pages, 2097 shapes) and stays read-only.

## Milestones

### Milestone 1: Protocol scaffold (P1)

**Status:** Completed — merged into `develop`.

### Milestone 2: Penpot REST adapter (P2)

**Status:** Completed — 154 tests green, clippy clean, merged into `develop`.

### Milestone 3: Change protocol (P3)

**Status:** Completed — merged into `develop` (fast-forward, 2026-12-28);
217 tests green, clippy clean; `mod-obj` and `add-obj`/`del-obj` proven live
end to end on the scratch file; the five semantic shape tools (incl. geometry
over Transit) are live verified there; the design file is restored from its
history (snapshot revn 62).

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
- 2026-12-28: end-to-end `add-obj` on the scratch file `e7772416-…`
  (`create-rect`): the rectangle is created, read back with the sent geometry,
  listed by the root frame, and removed again by `del-obj`; the second run
  (revn 70 → 72) confirmed the round trip. Tests: 195 green, clippy clean.
- 2026-12-28: semantic shape tools (`penpot_list_shapes`, `penpot_get_shape`,
  `penpot_rename_shape`, `penpot_create_rect`) with compact projections,
  shared argument validation, 4 new catalog entries. Tests: 203 green, clippy
  clean.
- 2026-12-28: file history (F-P4-1): `probe-history` named the snapshot RPCs
  (`restore-file-snapshot` exists, `restore-file-version` does not); the design
  file was restored to snapshot revn 62 (revn 68 → 69, HTTP 204). Tests: 211
  green, clippy clean.
- 2026-12-28: live shape-tool run on the scratch file (`add-rect`,
  `rename-shape`) and geometry experiments: JSON `mod-obj` writes scalars but
  not `selrect`/`points` (record-typed validation, F-P6-1). Tests: 212 green,
  clippy clean.
- 2026-12-28: Transit body for `update-file` (`transit.rs`), the short record
  tags `rect`/`point` discovered via a Transit read, `penpot_set_shape_geometry`
  live-verified on the scratch file (revn 79 → 83, `verified: true`); probes
  moved to `probes.rs`. Tests: 217 green, clippy clean.

- 2026-12-28: alignment with the official penpot-mcp sources (A–D, F-P8-1…4):
  legacy prefix `/api/main/methods/`, `x-client: penpotter` header on every
  Penpot request, Host/Origin guard (`PENPOTTER_ALLOWED_HOSTS`, loopback
  default, 403 + `-32000`) over the whole HTTP router, README section on the
  token kinds. Tests: 232 green, clippy clean.

- 2026-12-28: review follow-ups F-P7-1 … F-P7-5 handled in a guidance workflow on
  `feature/003-fix-review-findings`: cross-page frame rejected in
  `penpot_create_rect`, fallible `find_shape`/`find_shape_object` (malformed
  answer → `upstream.protocol`), drift guard covers the five shape tools,
  `transit::string` removed and ids UUID-validated, geometry schema requires
  at least one geometry key. Removed a stale unused import and a dead test
  helper in `tests/change_protocol.rs`. Tests: 222 green, clippy clean.

- 2026-12-28: default HTTP port changed from 3003 to 3004 (`PORT`,
  startup report, pinned fixture, README, `.vscode/mcp.json`, HTTP test
  harness); tests unchanged at 232 green, clippy clean.

- 2026-12-29 (review round, commit 1c3bff3): container-type guard (`frame`,
  `group`, `bool` need `recursive` even with an empty `shapes` list),
  `descendant_ids` follows the `shapes` lists like Penpot's `get-children-ids`,
  root frame refusal narrowed to the nil UUID and the page id, `deletedShapes`
  = planned minus remaining, USAGE text repaired (`set-geometry` line),
  negative tests assert `contract.invalid_arguments`, nested-subtree and
  parentId-only fixtures, imports migrated to `objects.rs`.
- 2026-12-29: `penpot_delete_shape` (sixth shape tool, 19 catalog entries): one
  `del-obj` change, read-back verification; the page root frame and page id are
  refused, a container needs `recursive: true` (Penpot's `delete-shape` removes
  the whole subtree with the same change). `files::find_page`/
  `descendant_ids`, `objects.rs` (RectBox + object builders moved out of
  files.rs), spike `make-probe-frame` and `delete-shape` diagnostics.
  Live on the scratch file: refusal without recursive, recursive delete of a
  probe frame + child (deletedShapes 2, verified true, revn 93 → 94), leaf
  delete (deletedShapes 1, verified true, revn 95 → 96). Tests: 241 green,
  clippy clean. Review round: container-type guard (frame/group/bool need
  recursive even with an empty shapes list), USAGE text repaired, negated tests
  assert the contract code, nested-subtree and parentId-only fixtures, imports
- 2026-12-29 (`feature/shape-detail-library`): `penpot_get_shape` gains the
  opt-in `include` selector (`text`, `fills`, `component`) — the compact
  projection is unchanged without it; `detail.rs`, `args.rs`
  (`optional_string_list`); the new bounded read tool `penpot_list_library`
  (`colors`, `typographies`, `components`, `tokens`) — `library.rs`,
  `files.rs` library readers, `dispatcher::dispatch_composite`; catalog
  extended (include property, 20th tool) and the drift-guard sample helpers
  learned array-typed properties; spike `list-library`; README updated.
  TDD: 8 detail tests and 6 library tests were red first (unknown argument /
  unknown tool). Review round: 19 findings (2 medium, 15 low, 2 info) — the
  medium ones (tolerant `token_sets`, drift guard sampling every enum value) and
  the cheap low ones fixed, three follow-ups tracked (F-SDL-1..3); a round-2
  review of the fixes raised five low/info doc and projection items, all fixed. Tests: 261
  green, clippy clean. Live smoke pending (no network in the session).
- 2026-12-29: `feature/shape-detail-library` merged into `develop` (fast-forward
  to `82e9090`, branch deleted). Post-merge verification on `develop`: clippy
  clean, 261 tests green, `cargo build --release` green (workspace: 5m59s,
  `target/release/penpotter-mcp-server.exe` 5.4 MB plus `penpotter-spike.exe`
  and `catalog-dump.exe`). `develop` is local only — `origin/develop` is two
  commits behind (push not requested).
- 2026-12-29 (`feature/tool-discoverability`): discoverability of the shape
  detail and the library reader. `wire::INSTRUCTIONS` is sent as the MCP
  `instructions` field of the `initialize` answer (one source for stdio,
  streamable HTTP and legacy SSE); the catalog descriptions of
  `penpot_list_shapes`, `penpot_get_shape` (and `include`) and
  `penpot_list_library` cross-reference each other instead of opening with
  "compact projection". README notes the handshake text. Tests: 262 green
  (new `initialize_announces_the_tool_surface_in_instructions`, red first),
  clippy clean.
- 2026-12-30 (`feature/007-write-tools`, branched from `0bc2af3`): fourteen
  write tools on top of a new composite registry (`registry.rs`, walked by the
  dispatcher instead of hardcoded branches): text (`penpot_set_shape_text`,
  `penpot_create_text`, `penpot_set_shape_typography`), pages
  (`penpot_create_page`, `penpot_rename_page`, `penpot_delete_page`,
  `penpot_duplicate_page`), shape types (`penpot_create_frame`,
  `penpot_create_ellipse`), properties (`penpot_set_shape_fills`,
  `penpot_set_shape_properties`), structure (`penpot_duplicate_shape`),
  history (`penpot_restore_snapshot`) and the generic `penpot_set_shape_attr`.
  New modules `content.rs` (pure text content tree), `edit.rs` (read → change
  → read-back session), `place.rs` (page/frame target shared with
  `penpot_create_rect`), `pages.rs`, `shape_types.rs`, `properties.rs`,
  `structure.rs`, `attrs.rs`, `snapshot.rs`, `text.rs`; catalog now 34 tools;
  drift-guard fixture carries a text leaf and a second empty page; new test
  files `text_tools.rs`, `page_tools.rs`, `shape_type_tools.rs`,
  `property_tools.rs`, `structure_attrs.rs`, `snapshot_tool.rs`,
  `registry_catalog.rs`. Deferred with follow-ups F-WT-1..7: path, image,
  group, rotation, reparent/z-order, subtree clone and the live verification
  of the new payloads. TDD red → green per package; tests green, clippy clean.
- 2026-12-30 (review round 1, findings R1–R13): fixed R1 (duplicate page maps
  source root references to the nil-uuid root), R2 (per-paragraph typography
  carry-over), R3/R13 (INSTRUCTIONS, catalog and README wording), R4 (`shapes`
  is reserved), R5 (filtered `deletedShapes`), R6 (remaining-work-plan line
  endings), R7 (snapshot `verified` meaning), R8 (parent cycle refused), R9
  (root-frame guard shared via `place::refuse_root_frame`), R10 (single page
  lookup, unused module `is_tool` removed), R12 part-fixed (object-array
  sample in the drift guard); R11 tracked as F-WT-8. Tests green, clippy
  clean.
- 2026-12-30 (review round 2, findings R2-1..R2-5, all low/info): fixed
  memory-bank line endings and the glued F-WT-8 row, removed `attrs::is_tool`,
  added the root-frame refusal tests for the property tools and reworded the
  reserved-attribute message. Tests green, clippy clean.
- 2026-12-30 (independent review, findings V1–V8): fixed V1 (child-before-parent
  duplicate fixture pins the reordering), V2 (README Pages wording), V3
  (registry order matches the catalog), V4 (`library::is_tool`/`shapes::is_tool`
  removed), V5 (`json_eq::json_equal` shared by attrs and properties), V6
  (root-frame guard resolves through `files::root_frame_id`), V7 (`args.invalid`
  for page clone errors); V8 accepted. Tests green, clippy clean.
- 2026-12-30 (live verification of the write tools, F-WT-7): ran the 34-tool
  build against the scratch file `e7772416-…` over stdio and streamable HTTP;
  thirteen tools verified live, two defects fixed and re-verified -
  `penpot_create_ellipse` now sends Penpot's shape type `circle` (an `ellipse`
  object is refused with `params-validation`; the malli `explain` lists the
  allowed types), and `penpot_set_shape_fills` compares the read-back in
  Penpot's stored camelCase form so a kebab-case fill alias verifies. New
  follow-ups F-WT-9 (stroke `strokeAlignment` needs a Transit keyword) and
  F-WT-10 (surface the malli `explain` in the error). Scratch file restored to
  snapshot `48990264-…`. Tests green, clippy clean.
- 2026-12-31 (`feature/007-write-tools`, round 3): live probe proved the
  Transit `mov-objects` change reparents (a JSON one is a silent no-op) and
  that `add-obj` stores the change's `parent-id`/`frame-id`, which makes the
  subtree clone a single `update-file` call with final ids/parents/shapes.
  `penpot_set_shape_rotation` corrected against Penpot's `apply-transform`
  pipeline (relative matrix e=f=0, own box as `selrect`). The live malli
  `explain` of the closed `StrokeAttrs`/`FillAttrs` maps named every
  keyword-typed fill/stroke enum; `transit::KEYWORD_ATTRS` +
  `validate_keyword_values` encode them and refuse invalid values locally.
  F-WT-8 handled: `files.rs` 530 -> 319, `probes.rs` 598 -> 322 non-comment
  LOC, new modules `changes.rs` (102), `diagnostics.rs` (142),
  `probes/changes.rs` (174), `probes/media.rs` (21), `probes/samples.rs` (86);
  new test files `fill_keywords.rs` (181), `move_shape.rs` (130),
  `group_verification.rs` (107).
  Live run on the scratch file (snapshot restored): move, group, subtree clone,
  rotation, stroke enums and gradient fill all `verified: true`; invalid enum
  refused locally. Tests green, clippy clean.
