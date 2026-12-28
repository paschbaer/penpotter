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

### F-P4-1 (high) — the `add-obj` probe bumped the design file's revision
- **Finding:** `probe-shapes <file-id>` sent four candidate `add-obj` changes
  to `update-file` on the design file `275e4692-9a43-8087-8008-ecb990b4ec08`,
  assuming a random, non-existent page id made a candidate harmless. Penpot
  accepted the two complete candidates (HTTP 200, answer carried a `lagged`
  queue entry) and bumped the file's revn 65 → 67. A re-read shows 5 pages,
  2213 shapes and no shape named "penpotter probe", so nothing visible was
  created — but the revision history of the user's design file was changed
  without approval.
- **Trigger point:** review of this feature branch and any further write
  probe.
- **Action:** (1) open — the user's decision on the two revisions (restore a
  version from Penpot's history or accept them) is still outstanding; (2) done
  — the scratch file `e7772416-37f3-8062-8009-2ab389d33b24` holds every write
  test from now on, the design file stays read-only; (3) done — the warning is
  in `add_obj_candidates` and in the README.
- **Origin:** live run of 2026-12-28.
- **Status:** Open (item 1)

### F-P5-1 (medium) — the semantic shape tools have no live coverage
- **Finding:** `penpot_list_shapes`, `penpot_get_shape`, `penpot_rename_shape`
  and `penpot_create_rect` stand on the live-proven `get-file`, `mod-obj` and
  `add-obj`/`del-obj` changes, but only the fake transport exercised the tools
  themselves — no MCP tool call ran against Penpot. The geometry tool
  (`x`/`y`/`width`/`height`) is not built: how a `mod-obj` `set` on the box
  interacts with `selrect` and `transform` is unverified.
- **Trigger point:** the first live run of the server (or a spike subcommand
  for the shape tools) and the implementation of the geometry tool.
- **Action:** required — the read tools are validated live (`penpotter-spike
  list-shapes` / `get-shape` on the design file: compact projections, 2097
  shapes → 50 returned); the write tools (`penpot_rename_shape`,
  `penpot_create_rect`) still have offline coverage only and must run against
  the scratch file `e7772416-37f3-8062-8009-2ab389d33b24`; then experiment with
  a box change there and build the geometry tool on what the read-back shows.
- **Origin:** P3 work of 2026-12-28.
- **Status:** Open (writes and geometry)

## Handled Follow-Ups

| ID | Finding | Resolution |
|---|---|---|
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
