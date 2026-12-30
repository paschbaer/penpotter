# Remaining Work Plan

Durable record of unresolved review findings and deferred work (see the
Findings Lifecycle rules in `AGENTS.md`). Reviewer reports and chat summaries
do not count as documentation.

## Entry Format

- **ID:** Short stable identifier
- **Finding:** What was found or deferred
- **Trigger point:** Concrete future scope, stage, or condition
- **Action:** Required action, or accepted observation with rationale
- **Origin:** Review, session, or decision that produced it
- **Status:** Open | Handled | Reclassified

## Open Follow-Ups

| ID | Finding | Trigger point | Action | Origin | Status |
|---|---|---|---|---|---|
| F-SDL-1 | `penpot_list_library` returns `data.tokensStatus` verbatim and unbounded (review F12, low) | next live Penpot run that reads a file carrying `tokensStatus` | bound the status projection (or project named keys once the live layout is known); accepted for now because the sampled status blob is small and the transport caps an answer at 8 MiB (`MAX_RESPONSE_BYTES`) | Review Agent sub-6a46cab1-4473-430a-a4b6-85b536afdc3a, 2026-12-29 | Open |
| F-SDL-2 | `penpot_get_shape include:["fills"]` returns `fills`/`strokes` as stored with no per-array cap (review F16, low) | `penpot_get_shape include:["fills"]` on a file whose shape carries an inline image fill | decide a size bound (e.g. count embedded image data) and document it; accepted for now because `fills` is documented as "as stored" and the transport caps the answer at 8 MiB | Review Agent sub-6a46cab1-4473-430a-a4b6-85b536afdc3a, 2026-12-29 | Open |
| F-SDL-3 | the five component-instance flag names (`componentRoot`, `componentId`, `componentFile`, `componentPath`, `mainInstance`) and the live `tokensLib`/`tokensStatus` layouts are unverified (review F17, info) | next live Penpot run against a file that carries a component and token sets (`penpotter-spike list-library <file-id>` for the library sections; `penpotter-spike raw-shape <file-id> <shape-id>` on a shape of a component for the stored flag names — the spike `get-shape` does not pass `include`) | confirm the names against the live answer and adjust `detail::COMPONENT_KEYS` / `files::token_sets` if they differ | Review Agent sub-6a46cab1-4473-430a-a4b6-85b536afdc3a, 2026-12-29 | Open |
| F-WT-1 | path creation (`penpot_create_path`) not implemented: Penpot's path `content` model is not documented in this repository | next live session that inspects a path shape (`penpotter-spike raw-shape <file-id> <shape-id>`), or a consumer request for path creation | dump a live path shape, map its `content`/`d` attributes into a builder and add the tool — group 3 of the write tools stays partially open until then | guidance workflow `session-60b1daef` (write tools), 2026-12-30 | Open |
| F-WT-2 | image creation (`penpot_create_image`) not implemented: needs the media upload RPC (`upload-file-media-object`) and the `fill-image` fill structure, neither mapped | a consumer request for image fills, or a live probe of the media upload RPC | map `upload-file-media-object`, build a `fill-image` fill and add the tool | guidance workflow `session-60b1daef`, 2026-12-30 | Open |
| F-WT-3 | group creation (`penpot_create_group`) not implemented: grouping existing shapes needs reparenting (children's `parentId`/`frameId` plus both `shapes` lists) | a consumer request for grouping, or the F-WT-5 live verification of reparenting | build the group object and the reparenting changes once the parent lists can be updated safely | guidance workflow `session-60b1daef`, 2026-12-30 | Open |
| F-WT-4 | rotation write not implemented (neither a tool nor an argument of `penpot_set_shape_properties`): the transform-matrix convention of Penpot (`rotation`, `transform`, `transformInverse`, `points`, `selrect`) is not documented here | a consumer request for rotation, or a live probe of a rotated shape from `get-file` | derive the matrix convention from a rotated live shape, implement it in `geometry.rs` with a pure rotation change and add the tool | guidance workflow `session-60b1daef`, 2026-12-30 | Open |
| F-WT-5 | reparenting and z-order not implemented: the `move-objects` change type is unverified and `penpot_set_shape_attr` does not repair the parents' `shapes` lists | a live probe of `update-file` with `move-objects` on the scratch file | verify the change payload, add a `penpot_move_shape` tool (parent/frame/index) that keeps both `shapes` lists consistent | guidance workflow `session-60b1daef`, 2026-12-30 | Open |
| F-WT-6 | subtree clone not implemented: `penpot_duplicate_shape` refuses a shape with children (add-obj ordering/frame registration for containers unproven) | a consumer request to clone a frame/group, or the F-WT-7 live run of the page duplicate (which already adds cloned containers parents-first) | verify the parents-first clone ordering live and lift the refusal with the same `pages::clone_objects` helper | guidance workflow `session-60b1daef`, 2026-12-30 | Open |
| F-WT-8 | `files.rs` (530 non-comment LOC) stays above the 501-LOC file budget and the write-tools diff grew it further (`add_page`/`mod_page`/`del_page`); the file was already over budget at `0bc2af3` (510) | next change that touches `files.rs` (new change builder or page helper) | move the page change builders into `pages.rs` (or a `changes/` module) and split the remaining file-model readers so `files.rs` returns below the budget | Review Agent sub-45d70199 (finding R11), 2026-12-30 | Open |
| F-WT-9 | a stroke that names `strokeAlignment` cannot be written through the JSON change body: Penpot answers HTTP 500 `assertion (invalid shape found …)` because the alignment is a keyword (`:inner`) that only a Transit-encoded body carries; `penpot_set_shape_fills` passes the map through and the caller sees the upstream error | a consumer request for stroke alignment, or the next live session that touches strokes | encode the `strokes` list with Transit keywords (`~:inner`) and send the change through `change::update_file_transit`, or refuse `strokeAlignment` with an invalid-arguments message naming the limitation; live-verified 2026-12-30: `strokeColor` + `strokeWidth` + `strokeOpacity` write fine | live verification, 2026-12-30 | Open |
| F-WT-10 | the tool error drops Penpot's malli `explain`: a validation answer carries `explain` (the failing schema path and the allowed shape types) while `response::penpot_message` keeps only `type`/`code`/`hint` | the next change that touches `response.rs` or an error message | append a bounded excerpt of `explain` to the upstream error message so a rejected payload is diagnosable without a raw probe | live verification, 2026-12-30 | Open |

## Handled Follow-Ups

| ID | Finding | Resolution |
|---|---|---|
| F-WT-7 | live verification of the fourteen write tools was pending | 2026-12-30, scratch file `e7772416-…` (revn 100, restored to snapshot `48990264-9594-81a5-8009-2d5444938751` afterwards, 2099 shapes): live-verified `set_shape_text`, `create_text`, `set_shape_typography`, `create_page`, `rename_page`, `duplicate_page`, `delete_page` (recursive), `create_frame`, `duplicate_shape`, `set_shape_properties`, `set_shape_attr`, `restore_snapshot`, `set_shape_fills`. Two defects fixed: `penpot_create_ellipse` sent `type: ellipse`, which Penpot's shape schema rejects (the ellipse type is `circle`), and `penpot_set_shape_fills` reported `verified: false` for a kebab-case fill key Penpot stored in camelCase; `strokeAlignment` stays open as F-WT-9 |
| F-P8-4 | README did not explain the two Penpot token kinds | README "Penpot access token" names the personal access token (`access-tokens` flag) and the MCP token (`urn:penpot:mcp-token`, type `mcp`, `:allow-mcp` routes, `mcp` or `access-tokens` flag), plus the `x-client` header |
| F-P8-3 | no Host/Origin guard on the HTTP endpoints (DNS rebinding / foreign pages) | `http/guard.rs`: `HostGuard` from `PENPOTTER_ALLOWED_HOSTS` (default `localhost, 127.0.0.1, [::1]`, `*` allows any, invalid entry is a startup error), applied as an axum layer over the whole router; 403 + JSON-RPC `-32000` naming the variable; `tests/host_guard.rs` (9 tests), env contract + pinned fixture updated |
| F-P8-2 | guest requests to Penpot's command routes hit `client-header-check` (403) | the HTTPS transport sends `x-client: penpotter`; test `every_request_sends_the_x_client_header` |
| F-P8-1 | `LEGACY_PATH_PREFIX` was `/api/main/`, a 404 on Penpot | `LEGACY_PATH_PREFIX = "/api/main/methods/"` (Penpot `app/rpc.clj`), configuration test and README corrected |
| F-P7-5 | the geometry tool schema admits a no-op call | `anyOf` over `x`/`y`/`width`/`height` and a description that names the constraint in `test-fixtures/tool-catalog.json`; test `the_geometry_schema_demands_at_least_one_geometry_key` |
| F-P7-4 | `transit::string` unused; `transit::uuid` unvalidated | `transit::string` removed; `transit::is_uuid` added and `change::update_file_transit` rejects a non-UUID file/session id before building the body; test `a_non_uuid_id_is_rejected_before_the_change_is_sent` |
| F-P7-3 | the catalog drift guard skipped the shape tools | `tests/catalog_mapping_drift.rs` now selects `shapes::is_tool` entries too, samples ids as UUIDs and integers/numbers per schema type, serves a readable fake `get-file` and asserts the same `!is_error` contract for all 18 tools; sensitivity was verified manually (fixture `maxLength` tampered to 251, and the number sample tampered to a string — each made the guard fail before the revert) |
| F-P7-2 | a malformed `get-file` body became `contract.invalid_arguments` | `files::find_shape` / `files::find_shape_object` return `Result<Option<..>>` (option A of the decision framework), every call site propagates; test `an_unreadable_file_answer_is_a_protocol_error` (get_shape, rename_shape, set_shape_geometry) |
| F-P7-1 | `penpot_create_rect` accepted a frame from another page | the frame is resolved through the page-carrying lookup and rejected when its page differs from the target page; test `create_rect_rejects_a_frame_from_another_page` |
| F-P7-10 | placeholder test without an assertion (`change_protocol.rs`) | test removed (217 tests green) |
| F-P7-9 | merged doc comment in `files.rs` | stray prefix removed |
| F-P7-8 | memory-bank contradicted the code (tool count, change-log order, duplicate entry) | `progress.md` corrected (18 tools, chronological change log) |
| F-P7-7 | `geometry.rs` header still said "not wired into a tool yet" | header describes the Transit path |
| F-P7-6 | README documented a flag-style spike CLI the binary rejects | README uses the positional subcommands |
| F-P6-1 | geometry writes blocked by record-typed shape validation | 2026-12-28: user chose option (a), Transit. `transit.rs` encodes the change with the tags Penpot's reader understands (`~#rect`, `~#point`), the transport sends `application/transit+json`; live on the scratch shape `63663bf8-…`: `set-geometry x=70`, `x=40`, `width=150`/`120` all answered HTTP 200 (revn 79 → 83) and the read-back showed `verified: true` with box, `selrect` and `points` matching. Tool `penpot_set_shape_geometry` (18 catalog entries), 6 tests in `tests/transit_geometry.rs` |
| F-P5-1 | semantic shape tools had no live coverage | `penpotter-spike list-shapes` / `get-shape` ran against the scratch file (compact projections, 50 of 2097 shapes); `add-rect` (`penpot_create_rect`) created `63663bf8-…` (revn 72 → 73, verified) and `rename-shape` (`penpot_rename_shape`) renamed it and back (revn 73 → 74 and 76 → 77, verified). The geometry part moved to F-P6-1 |
| F-P4-1 | the `add-obj` probe bumped the design file's revision 65 → 67 | 2026-12-28: user decision was to restore from Penpot's history; `penpotter-spike restore-snapshot 275e4692-… e7772416-37f3-8062-8009-2a99ef2189a0` (snapshot revn 62, the last before the probe) answered HTTP 204 and moved the file to revn 69 with that snapshot's content (4 pages, 2097 shapes, shape `2e037932-…` named "Text"); the file stays read-only, write tests use the scratch file |
| F-P1-12 | stdio answered `-32601` for non-object bodies | frame validation in `wire.rs` (`-32600`), regression test |
| F-P1-13 | `PenpotterError.retryable` never projected | `PenpotterError::text()` carries the ` (retryable)` marker |
| F-P1-14 | unused catalog helpers, unused `_meta` | helpers removed, `_meta` documented as wire payload |
| F-P1-15 | untested transport surface (DELETE, session id echo) | `http_transport.rs` scenarios |
| F-P1-16/17 | accepted observations | documented in `progress.md` |
| F-P1-18 | reclassified as non-finding | catalog projection keeps catalog order |
| F-P2-1(d) | `duplicate-file` parameter doubt | reopened above as F-P2-1 after the second review round |
| F-P2-1 | write-RPC parameter keys only partially schema-confirmed | `penpotter-spike probe-shapes` against design.penpot.app (2026-12-28): all 12 adapter bodies pass `params-validation` (each ends in `object-not-found`), so every key set is confirmed |
| F-P3-1 | `add-obj` only schema-confirmed, never applied | `penpotter-spike create-rect` on the scratch file `e7772416-37f3-8062-8009-2ab389d33b24` (2026-12-28): `add-obj` created the 120×80 rectangle in the page's root frame (revn 68 → 69), the read-back shows the shape with the sent geometry and the root frame listing its id; `del-obj` removed it again (revn → 70), confirmed by a second read-back; a second run (revn 70 → 72) repeated the round trip |
| P2-R1..R15, R17 | response cap, token redaction, redirects off, timeout clamp, blank search term, dead code, per-command test, drift guard, test placement | fixed in `d54f488` / `b368b69` with regression tests |
| P2-R16, R18, N5 | accepted observations | unused `meta`, `.guidance/` bookkeeping, `StartupConfig` Debug |

## Accepted Observations

- `PenpotterError.retryable` is expressed in the agent-facing text rather than
  a separate payload field.
- The workspace keeps `.guidance/` (workflow configuration) under version
  control; `arch-gate` is `required: false` until a GitNexus index exists.
