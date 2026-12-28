# Active Context

## Current Focus

P1 scaffold of the penpotter MCP server is implemented on
`feature/001-penpotter-scaffold` (guidance session
`session-4825140c-7930-4c8a-baa2-c7da6439241a`).

## Current State

- `crates/penpotter-core`: ports (ToolDispatcher, ToolCatalog, progress, error).
- `crates/penpotter-mcp-server`: wire, stdio, streamable HTTP, legacy SSE,
  startup env contract, frozen catalog (`penpotter_info`), stub dispatcher.
- Tests: 71 across ports_contract, protocol_behavior, stdio_e2e,
  http_transport, legacy_sse_lifecycle, startup_contract, structure, plus 34
  in-module unit tests of the SSE primitives.
- `.guidance/operations.json`: forge-specific test gates replaced by one `test`
  operation (`cargo test --workspace --quiet --no-fail-fast`);
  `capture-session-lessons` scope repointed to `penpotter-lessons`.

## Next Actions

1. P2: add `crates/penpotter-adapter-penpot` (REST API v2.17 client, token
   auth) implementing `ToolDispatcher`.
2. Define the Penpot domain tool catalog (get-projects, get-file,
   get-project-files, search-files) and regenerate the frozen fixture.
3. Verify the `arch-gate` (GitNexus index) availability for this path.

## Open Questions

- `arch-gate` requires a GitNexus index for D:/repos/penpotter; not yet indexed.
- `.guidance/policies.json`, `guidance.json` and `downstream-servers.json` are
  instance-scoped — workspace edits are ignored (reported by start_workflow).
