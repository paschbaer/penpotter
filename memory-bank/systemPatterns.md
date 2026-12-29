# System Patterns

## Architecture Overview

Three bounded contexts:\n\n- **BC-1 Server Core Ports** (`crates/penpotter-core`): `ToolDispatcher`,
  `ToolCatalog`, `ProgressEvent`/`ProgressSink`/`ProgressSinkFactory`,
  `PenpotterError`/`ErrorCode`. No I/O.
- **BC-2 Protocol Surface** (`crates/penpotter-mcp-server`): `wire`,
  `stdio`, `http` (+ `auth`, `media`, `progress`), `sse` (legacy HTTP+SSE),
  `progress_stream`, `startup` (+ `report`), `registration`, `stub`.
- **BC-3 Composition Root** (`src/main.rs`, `src/bin/catalog_dump.rs`): selects
  the transport and wires the concrete dispatcher.

## Boundaries

- The server crate depends on `penpotter-core` only (asserted by
  `tests/structure.rs`).
- Adapters (the future Penpot REST client) implement `ToolDispatcher` and are
  wired in `main.rs` (DIP).
- The frozen catalog in `test-fixtures/tool-catalog.json` is the single source
  of truth for `tools/list`; the embedded copy must stay byte-equal.

## Error Handling

- Undecodable JSON -> `-32700`; unknown method -> `-32601`; unknown tool ->
  tool result with `isError: true` (never a JSON-RPC error).
- Catastrophic dispatch failures degrade to `-32603` instead of panicking.
- Startup fails closed: a defaulted non-loopback bind host is rejected.
