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

### F-P3-1 (medium) — `add-obj` accepted by validation, not yet applied
- **Finding:** `mod-obj` plus a `set` operation is proven live (revn 63 → 64,
  confirmed by read-back). `add-obj` is only schema-confirmed: Penpot's malli
  validation names `[:changes 0 :obj :x]` (with `:y`, `:width`, `:height`) and
  then `[:changes 0 :obj :selrect]` as required, and a complete geometry
  candidate answers HTTP 200 — but no `add-obj` has been applied and read back
  in a file.
- **Trigger point:** the first end-to-end `add-obj` run on a scratch file, or
  the implementation of `penpot_create_rect`.
- **Action:** required — apply one `add-obj` against a scratch file, verify by
  reading the file back (the shape exists with the sent geometry), then remove
  it.
- **Origin:** P3 planning plus the live run of 2026-12-28.
- **Status:** Open

### F-P4-1 (high) — the `add-obj` probe bumped the design file's revision
- **Finding:** `probe-shapes <file-id>` sent four candidate `add-obj` changes
  to `update-file` on the design file `275e4692-9a43-8087-8008-ecb990b4ec08`,
  assuming a random, non-existent page id made a candidate harmless. Penpot
  accepted the two complete candidates (HTTP 200, answer carried a `lagged`
  queue entry) and bumped the file's revn 65 → 67. A re-read shows 5 pages,
  2213 shapes and no shape named "penpotter probe", so nothing visible was
  created — but the revision history of the user's design file was changed
  without approval.
- **Trigger point:** any further write probe or tool call, and the review of
  this feature branch.
- **Action:** required — (1) ask the user how to treat the two revisions (and
  whether to restore a version in Penpot's history); (2) obtain a scratch file
  before any further write test; (3) keep the warning in `add_obj_candidates`
  and in the README so the assumption is not repeated.
- **Origin:** live run of 2026-12-28.
- **Status:** Open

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
| P2-R1..R15, R17 | response cap, token redaction, redirects off, timeout clamp, blank search term, dead code, per-command test, drift guard, test placement | fixed in `d54f488` / `b368b69` with regression tests |
| P2-R16, R18, N5 | accepted observations | unused `meta`, `.guidance/` bookkeeping, `StartupConfig` Debug |

## Accepted Observations

- `PenpotterError.retryable` is expressed in the agent-facing text rather than
  a separate payload field.
- The workspace keeps `.guidance/` (workflow configuration) under version
  control; `arch-gate` is `required: false` until a GitNexus index exists.
