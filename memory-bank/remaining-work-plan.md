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

### F-P6-1 (medium) — geometry writes are blocked by record-typed shape validation
- **Finding:** a JSON `mod-obj set` of `selrect` or `points` is rejected by
  `update-file` (HTTP 500, code `assertion`, "invalid shape found …"): the
  malli error names `[:selrect]` with schema `[:fn app.common.geom.rect/rect?]`
  and `[:points 0]` with schema `:app.common.geom.point/point`. Penpot's
  `rect?` is `(instance? Rect o)` and a point must be a `Point` record; a JSON
  body can only produce plain maps. The scalars `x`/`y`/`width`/`height` are
  accepted (HTTP 200, revn 75) but leave `selrect` and `points` stale, which
  makes the stored shape inconsistent — not shippable as a tool.
  `skip-validate` in the `update-file` body does not bypass the check.
- **Trigger point:** the implementation of a geometry tool
  (`penpot_set_shape_geometry`) — a decision is needed before any code.
- **Action:** required — pick the write path: (a) transit-encoded
  `update-file` bodies with tagged `Rect`/`Point` records (the protocol the
  frontend speaks; needs a transit codec and a content type on the transport),
  (b) `del-obj` + `add-obj` with the full modified object (JSON only, but the
  shape loses its z-order position and the history shows delete + add),
  (c) leave geometry out for now. The pure mapping for (a)/(b) is prepared in
  `crates/penpotter-adapter-penpot/src/geometry.rs`.
- **Origin:** live run of 2026-12-28 against the scratch file.
- **Status:** Open

## Handled Follow-Ups

| ID | Finding | Resolution |
|---|---|---|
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
