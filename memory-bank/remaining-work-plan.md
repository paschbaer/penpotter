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

None from the P1 review (all medium and low findings are handled, see below).

Deferred work that is not a review finding is tracked in `progress.md`
("Planned"): live smoke test of the write RPCs, team operations, `arch-gate`
after the GitNexus index.

## Handled Follow-Ups

### P1 review `sub-8d757b04-2820-4a40-9621-04a8c2655bb8` (session `session-4825140c-7930-4c8a-baa2-c7da6439241a`)

| ID | Sev | Finding | Fix + regression coverage |
|---|---|---|---|
| F-P1-1 | medium | `sse/dispatch_tests.rs` was never declared as a module | `#[cfg(test)] #[path = "dispatch_tests.rs"] mod tests;` in `sse/dispatch.rs` |
| F-P1-2 | medium | catalog drift test compared the embedded copy with the same fixture only | `tools_list_response_equals_the_frozen_fixture` asserts the response against the fixture; structural catalog validation |
| F-P1-3 | medium | `startup_report` hardcoded `"transport": "http"` | derived from `cfg.transport`; test `stdio_report_names_the_stdio_transport` |
| F-P1-4 | medium | startup-report fixture pinned the local workspace path | fixture stores `__WORKSPACE__`; the test substitutes `C:/fixture/workspace` |
| F-P1-5 | medium | wire-level catalog gate made the dispatcher `ToolNotFound` branch unreachable | gate removed from `wire.rs`; unknown tools are answered by the dispatcher |
| F-P1-6 | medium | legacy SSE lifecycle untested | `tests/legacy_sse_lifecycle.rs`: stream open, capacity 503, initialize round trip, `-32002` before initialize |
| F-P1-7 | medium | `assert_loopback` could never fail in production | `PENPOTTER_ALLOW_NON_LOOPBACK` opt-in; non-loopback hosts are refused unless opted in |
| F-P1-8 | medium | public-API unit tests lived inside `src/` | moved to `tests/progress_stream.rs` and `tests/sse_primitives.rs` |
| F-P1-9 | low | residual prose/IDs from the removed scaffold | markers removed; structure guard needle list extended |
| F-P1-10 | low | literal `\n` in doc comments | fixed in `main.rs`, `sse/dispatch.rs`, `startup.rs` |
| F-P1-11 | low | mixed line endings, no `.gitattributes` | `.gitattributes` added |
| F-P1-12 | low | stdio answered `-32601` for non-object bodies while HTTP answered `-32600` | `wire.rs` validates the frame shape (`!is_object()` or non-string `method` → `-32600`, id echoed when known); tests `a_non_object_body_is_an_invalid_request_not_a_method_not_found`, `a_message_without_a_method_is_an_invalid_request` |
| F-P1-13 | low | `PenpotterError.retryable` was never projected | `PenpotterError::text()` appends ` (retryable)`; `Display` and the tool-result frame share the text; tests `a_retryable_error_is_marked_as_such_in_the_tool_result` + `error_projects_to_an_mcp_tool_result_frame` (non-retryable carries no marker) |
| F-P1-14 | low | unused catalog helpers (`len`, `is_empty`, `schema_for`, `offers`) | removed; `names()`, `tools_list_value()`, `surface_canonical_json()` stay (used by tests) |
| F-P1-15 | info | untested transport surface (`DELETE /mcp`, `mcp-session-id`, `tools/call` chain) | tests `delete_mcp_is_method_not_allowed`, `an_inbound_session_id_is_echoed_but_never_minted`, and `tests/end_to_end.rs` (spawned binary, stdio → router → Penpot adapter → loopback fake server) |

### Reclassified

- **F-P1-18 (info) — `arch-gate` wiring / stale counts:** `arch-gate` set to
  `required: false` (no GitNexus index for this workspace); the memory bank no
  longer quotes test counts. Revisit when the workspace is indexed.

## Accepted Observations

- **F-P1-16 (info):** the env-mutating startup test writes process-global
  variables; safe while it is the only env-mutating test in that binary.
- **F-P1-17 (info):** red-to-green evidence is reported in the submission, not
  in git history.
- **F-P1-14/payload (info):** the dispatcher port carries the request's `_meta`
  object although no dispatcher reads it today. Accepted: the parameter keeps
  the port stable for transports that need request metadata, and the port
  documentation states that it is currently unread.
