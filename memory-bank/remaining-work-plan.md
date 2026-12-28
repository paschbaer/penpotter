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

### F-P2-1 (medium) — `penpot_duplicate_file` may need a `name` argument
- **Finding:** `duplicate-file` is mapped with `file-id` only; the published
  Penpot endpoint docs list no parameter schema, so a required `name` cannot be
  ruled out. If it is required, that one tool always fails upstream.
- **Trigger point:** the first live smoke test against a Penpot v2.17 instance,
  or any access to `backend/src/app/rpc/commands/files*.clj`.
- **Action:** required — confirm the `duplicate-file` params and either add an
  optional/required `name` (catalog + `body.rs` + test + README) or record the
  confirmed signature here.
- **Origin:** independent review `sub-91859c8a-ae20-4747-abbe-16f3a658aa27`
  (P2, session `session-180d0886-369e-4316-8085-c8ea6cbd663b`), finding R1.
- **Status:** Open

## Handled Follow-Ups

| ID | Severity | Finding | Resolution |
|---|---|---|---|
| F-P1-12 | low | stdio answered `-32601` for non-object bodies | frame validation in `wire.rs`, `-32600` on both transports |
| F-P1-13 | low | `retryable` never projected | `PenpotterError::text()` adds ` (retryable)`, asserted |
| F-P1-14 | low | dead catalog helpers | removed; `names()`, `tools_list_value()`, `surface_canonical_json()` kept |
| F-P1-15 | info | untested HTTP branches | `DELETE /mcp` and the `mcp-session-id` echo are covered |
| R2 | medium | unbounded response read | 8 MiB cap, `TransportError::TooLarge`, loopback test |
| R3 | medium | `PenpotRequest` Debug printed the token | hand-written redacting Debug + token-redaction tests |
| R4 | medium | malformed token reported as transport outage | validated in `PenpotConfig`, `contract.configuration_invalid` |
| R5 | low | blank `searchTerm` rejected despite schema | blank counts as absent |
| R6 | low | redirects followed on a JSON-RPC POST | `Policy::none()`, 302 keeps its status |
| R7 | low | unbounded timeout | clamped to 100-120000 ms |
| R8 | low | dead `mutates()` and wrapper | removed; `build_body` re-exported |
| R9 | low | tests weaker than their names | per-command valid-argument table asserts the recorded endpoint |
| R10 | low | no catalog/mapper drift guard | new `tests/catalog_mapping_drift.rs` |
| R11 | low | doc hygiene (literal `\n`, broken sentence, stale vocabulary) | fixed in `reqwest_transport.rs`, `main.rs`, `startup.rs`, `registry.rs`, `progress_stream.rs` |
| R12 | info | `-32600` id echo differed between transports | HTTP reuses `wire::invalid_request_frame` |
| R13 | info | startup report always said `http`; unknown `--transport` ignored | report derives the transport; unknown value is fatal |
| R14 | info | README overstated the drift guard | reworded |
| R15 | info | mixed-domain `sse_primitives.rs` | split into `sse_audit.rs`, `sse_session.rs`, `sse_registry.rs` |
| R17 | info | loopback opt-in is a breaking change | called out in README |

## Accepted Observations

- **R16 (info):** `ToolDispatcher::call` carries an unused `meta` parameter and
  returns `Value` instead of `Result` — accepted as the documented DIP seam;
  widening it (per-call timeouts, cancellation) is a deliberate future change.
- **R18 (info):** `.guidance/` bookkeeping is tracked alongside product code —
  accepted so the gates stay reproducible; no product code, no secrets.
