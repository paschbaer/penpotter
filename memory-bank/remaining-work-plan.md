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

### F-P2-1 (medium) — write-RPC parameters only partially schema-confirmed
- **Finding:** `create-file`/`create-project` are confirmed against the Penpot
  backend schemas; `rename-file`, `rename-project`, `duplicate-file` and the
  `delete-*` RPCs rest on the endpoint docs. `duplicate-file` is sent with
  `file-id` only — a required `name` would be rejected by the backend.
- **Trigger point:** first live run of `penpotter-spike` against a Penpot
  instance (or any user report of a rejected write).
- **Action:** required — confirm each body against the instance and adjust
  `body.rs` plus the catalog schemas.
- **Origin:** P2 independent review (session
  `session-180d0886-369e-4316-8085-c8ea6cbd663b`).
- **Status:** Open

### F-P3-1 (medium) — change protocol modelled from sources, not confirmed live
- **Finding:** `mod-obj` with a `set` operation is built from Penpot's
  `changes.cljc`/`files_update.clj` sources; no live confirmation that the
  backend accepts the exact JSON body, nor that `revn`/`vern` are the only
  concurrency fields needed.
- **Trigger point:** live run of `penpotter-spike --rename` (needs
  `PENPOTTER_PENPOT_TOKEN` and a scratch file).
- **Action:** required — run the spike, record the verdict, and only then
  promote the builders into MCP tools.
- **Origin:** P3 planning (session `session-180d0886-369e-4316-8085-c8ea6cbd663b`).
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
| P2-R1..R15, R17 | response cap, token redaction, redirects off, timeout clamp, blank search term, dead code, per-command test, drift guard, test placement | fixed in `d54f488` / `b368b69` with regression tests |
| P2-R16, R18, N5 | accepted observations | unused `meta`, `.guidance/` bookkeeping, `StartupConfig` Debug |

## Accepted Observations

- `PenpotterError.retryable` is expressed in the agent-facing text rather than
  a separate payload field.
- The workspace keeps `.guidance/` (workflow configuration) under version
  control; `arch-gate` is `required: false` until a GitNexus index exists.
