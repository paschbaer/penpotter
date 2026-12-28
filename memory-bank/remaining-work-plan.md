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

### F-P1-12 (low) — stdio answers -32601 for non-object bodies
- **Finding:** `stdio` maps an array or non-object JSON body to `-32601`, while
  the HTTP transport answers `-32600` for the same input. Inconsistent.
- **Trigger point:** next touch of `crates/penpotter-mcp-server/src/stdio.rs`
  or a client that sends malformed frames.
- **Action:** required — align the stdio invalid-request mapping with HTTP.
- **Origin:** independent review `sub-8d757b04-2820-4a40-9621-04a8c2655bb8`
  (P1, session `session-4825140c-7930-4c8a-baa2-c7da6439241a`).
- **Status:** Open

### F-P1-13 (low) — `PenpotterError.retryable` is never projected
- **Finding:** the error type carries a `retryable` flag that no consumer reads;
  tool results do not expose it.
- **Trigger point:** when the P2 Penpot adapter starts returning retryable
  upstream errors.
- **Action:** required — project the flag in the tool-result text (or drop it).
- **Origin:** same review.
- **Status:** Open

### F-P1-14 (low) — unused catalog helpers, raw `_meta` passed to the port
- **Finding:** `ToolCatalog::len/is_empty/names/schema_for/offers` have no
  callers; the dispatcher port receives the raw wire `_meta` object.
- **Trigger point:** P2, when the real tool catalog and a dispatcher that uses
  the catalog exist.
- **Action:** required — use or remove the helpers; decide whether the port
  needs `_meta` at all.
- **Origin:** same review.
- **Status:** Open

### F-P1-15 (info) — untested surface
- **Finding:** `DELETE /mcp`, `mcp-session-id` echo, `tools/call` body handling
  and the media-type helpers are not covered by dedicated tests.
- **Trigger point:** P2 when the tool surface grows.
- **Action:** required — add scenarios with the new tools.
- **Origin:** same review.
- **Status:** Open

### F-P1-18 (info) — memory-bank counts / arch-gate wiring
- **Finding:** the memory bank quoted a stale test count; `arch-gate` was
  `required: true` but not wired into a `beforeExit` list (no GitNexus index for
  this workspace).
- **Trigger point:** handled now for `arch-gate` (`required: false`, decision
  2026-12-28); counts are kept out of the memory bank.
- **Action:** observation accepted; revisit `arch-gate` once the workspace is
  indexed.
- **Origin:** same review.
- **Status:** Reclassified

## Handled Follow-Ups

All medium findings of the P1 review were fixed in the follow-up round
(commit "fix: address P1 review findings"):

| ID | Sev | Finding | Fix + regression coverage |
|---|---|---|---|
| F-P1-1 | medium | `sse/dispatch_tests.rs` was never declared as a module | `#[cfg(test)] #[path = "dispatch_tests.rs"] mod tests;` in `sse/dispatch.rs`; 3 tests run (`tests/sse_primitives` + lib unit count 3) |
| F-P1-2 | medium | catalog drift test compared the embedded copy with the same fixture only | `tools_list_response_equals_the_frozen_fixture` asserts the `tools/list` response against the fixture; new `every_catalog_entry_declares_a_unique_name_description_and_object_schema` structurally validates the catalog |
| F-P1-3 | medium | `startup_report` hardcoded `"transport": "http"` | derived from `cfg.transport` (`Transport::as_str`); new test `stdio_report_names_the_stdio_transport` |
| F-P1-4 | medium | startup-report fixture pinned the local workspace path | fixture stores `__WORKSPACE__`; the test substitutes `C:/fixture/workspace` |
| F-P1-5 | medium | wire-level catalog gate made the dispatcher `ToolNotFound` branch unreachable | gate removed from `wire.rs`; unknown tools are answered by the dispatcher (`StubDispatcher` → `ToolNotFound`), test asserts the tool-result error |
| F-P1-6 | medium | legacy SSE lifecycle untested | `tests/legacy_sse_lifecycle.rs`: stream open + endpoint frame, session capacity 503, initialize round trip, `-32002` before initialize |
| F-P1-7 | medium | `assert_loopback` could never fail in production | new `PENPOTTER_ALLOW_NON_LOOPBACK` opt-in; non-loopback hosts are refused unless opted in; covered in `startup_contract.rs` |
| F-P1-8 | medium | public-API unit tests lived inside `src/` | moved to `tests/progress_stream.rs` and `tests/sse_primitives.rs` |
| F-P1-9 | low | residual prose/IDs from the removed scaffold | `FR-*`/`specs/*` markers and the workflow-session wording removed; structure guard needle list extended |
| F-P1-10 | low | literal `\n` in doc comments | fixed in `main.rs`, `sse/dispatch.rs`, `startup.rs` |
| F-P1-11 | low | mixed line endings, no `.gitattributes` | `.gitattributes` added (`* text=auto`, `*.cmd text eol=crlf`) |

## Accepted Observations

- **F-P1-16 (info):** the env-mutating startup test writes process-global
  variables; safe while it is the only env-mutating test in that binary.
- **F-P1-17 (info):** red-to-green evidence is reported in the submission, not
  in git history.
