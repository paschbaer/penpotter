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

### F-P7-1 (medium) — `penpot_create_rect` accepts a frame from another page
- **Finding:** the `frameId` check only verifies `type == "frame"`
  (`shapes.rs`; `files::find_shape_object` searches every page), so
  `pageId: A` with a frame of page B passes validation and sends an
  inconsistent `add-obj` (`page-id: A`, `frame-id: B`). Penpot's malli check
  does not look at file state.
- **Trigger point:** the next change to `penpot_create_rect` or any review of
  the shape tools.
- **Action:** required — reject the frame unless the shape's page equals the
  requested page; add a two-page regression test.
- **Origin:** independent review of the branch, 2026-12-28.
- **Status:** Open

### F-P7-2 (medium) — a malformed `get-file` body becomes `contract.invalid_arguments`
- **Finding:** `files::find_shape` / `find_shape_object` end in
  `page_entries(file).ok()?`, so an unreadable answer turns into "shape not in
  file" (`contract.invalid_arguments`) instead of `upstream.protocol`; the
  lookup path never emits the protocol code.
- **Trigger point:** the next change to the file model or the error contract.
- **Action:** required — return `Result<Option<..>, PenpotterError>` and
  propagate the parse error; cover the tool path with a malformed answer.
- **Origin:** independent review of the branch, 2026-12-28.
- **Status:** Open

### F-P7-3 (medium) — the catalog drift guard skips the five shape tools
- **Finding:** `tests/catalog_mapping_drift.rs` selects `penpot_entries()`
  through `PenpotCommand::from_tool_name`, which excludes the shape tools
  (`shapes::is_tool`). The README claims the guard covers every advertised
  `inputSchema`; for the shape tools only names, schema acceptance and unknown
  keys are checked — a changed `maxLength` or an extra `required` key in the
  catalog would fail no test.
- **Trigger point:** the next shape-tool or catalog-schema change.
- **Action:** required — extend the filter with `shapes::is_tool`, give
  `sample()` a numeric value, cover the five tools.
- **Origin:** independent review of the branch, 2026-12-28.
- **Status:** Open

### F-P7-4 (low) — `transit::string` is unused; `transit::uuid` does not validate
- **Finding:** the escaping helper `transit::string` is only called from a unit
  test and `uuid()` prefixes `~u` onto any string, so the first string-valued
  attribute added to a Transit change would be emitted unescaped and a bad
  `fileId` would become an invalid `~u...` token.
- **Trigger point:** the next Transit-encoded change or tool argument.
- **Action:** required — route string values through `transit::string` and
  validate the UUID shape (or drop the unused helper).
- **Origin:** independent review of the branch, 2026-12-28.
- **Status:** Open

### F-P7-5 (low) — the geometry tool schema admits a no-op call
- **Finding:** `penpot_set_shape_geometry` declares `fileId` and `shapeId` as
  the only required keys, so a schema-conformant call without any of
  `x`/`y`/`width`/`height` reaches the runtime and fails with
  "no geometry change".
- **Trigger point:** the next edit of the shape-tool schemas.
- **Action:** optional — state the constraint in the tool description and
  require at least one geometry key (`minProperties` or `anyOf`).
- **Origin:** independent review of the branch, 2026-12-28.
- **Status:** Open

## Handled Follow-Ups

| ID | Finding | Resolution |
|---|---|---|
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
