# penpotter — penpotter MCP server

MCP server for the Penpot REST API (v2.17). P1 scaffolds the protocol and
transport layer: the server speaks MCP over stdio, streamable HTTP and the
legacy HTTP+SSE transport, serves a frozen tool catalog and dispatches every
`tools/call` through the `penpotter_core::ToolDispatcher` port.

## Layout

```text
crates/
  penpotter-core/         ports: ToolDispatcher, ToolCatalog, ProgressSink*, PenpotterError
  penpotter-mcp-server/   protocol layer: wire, stdio, http (+auth/media/progress), sse, startup, registration
  penpotter-adapter-penpot/  (P2) Penpot REST API adapter
```

The server crate depends only on the port crate; the composition root
(`src/main.rs`) wires the concrete dispatcher. P1 ships one stub tool,
`penpotter_info`; the Penpot REST client arrives in P2.

## Tools

| Tool | Status | Behaviour |
|---|---|---|
| `penpotter_info` | P1 stub | returns server name, version and transport as JSON text |

The frozen catalog lives in `test-fixtures/tool-catalog.json` and is embedded at
compile time (`registration::CATALOG_JSON`); a drift test asserts both copies
are byte-equal.

## Transports

- **stdio** (default): newline-delimited JSON-RPC; `initialize`, `ping`,
  `tools/list`, `tools/call`; notifications stay unanswered; undecodable input
  yields `-32700`, unknown methods `-32601`.
- **streamable HTTP** (`--http` / `--transport http` / `PENPOTTER_TRANSPORT=http`):
  `POST /mcp`, `GET /health`, `GET|DELETE /mcp` -> 405 `-32000`; batch bodies are
  rejected with 400 `-32600`; notifications return 202 with an empty body; SSE
  upgrade when `Accept` contains `text/event-stream` and `_meta.progressToken`
  is present. `Accept` must contain both `application/json` and
  `text/event-stream` (406 otherwise); `Content-Type` must be
  `application/json` (415 otherwise).
- **legacy HTTP+SSE**: `GET /sse` opens a session stream, `POST /messages`
  acknowledges JSON-RPC messages whose answers arrive on that stream; session
  count, idle timeout and lifetime are bounded.

Bearer auth: set `PENPOTTER_AUTH_TOKEN` and every HTTP endpoint requires
`Authorization: Bearer <token>` (timing-safe digest compare).

## Configuration

| Variable | Default | Role |
|---|---|---|
| `PENPOTTER_BIND_HOST` | `127.0.0.1` | bind host; a non-loopback host is refused unless opted in |
| `PENPOTTER_ALLOW_NON_LOOPBACK` | unset | operator opt-in (`1`/`true`) for a non-loopback bind host (containers) |
| `PORT` | `3003` | HTTP listen port |
| `PENPOTTER_WORKSPACE_ROOT` | cwd | workspace root |
| `PENPOTTER_AUTH_TOKEN` | unset | enables bearer auth when set |
| `PENPOTTER_TRANSPORT` | `stdio` | `http` selects the streamable-HTTP transport |
| `PENPOTTER_SSE_KEEP_ALIVE_MS` | `15000` | SSE keepalive interval |
| `PENPOTTER_SSE_MAX_SESSIONS` | `32` | max concurrent legacy SSE sessions |
| `PENPOTTER_SSE_SESSION_IDLE_MS` | `900000` | legacy SSE idle timeout |
| `PENPOTTER_SSE_SESSION_MAX_LIFETIME_MS` | `28800000` | legacy SSE absolute lifetime |
| `KEEP_ALIVE_TIMEOUT_MS` | `65000` | HTTP keep-alive timeout (`headersTimeout` = +5000) |

The resolved bind host must be loopback (fail-closed): `0.0.0.0` or any other
host is refused unless `PENPOTTER_ALLOW_NON_LOOPBACK=1` is set; with the opt-in
the assertion is skipped and the report shows `loopbackAssert: false`.

`--print-startup-report` prints the startup report (transport, endpoints, bind,
keep-alive, ready line, health payload, env inventory); the pinned copy lives in
`crates/penpotter-mcp-server/tests/compat/startup-report.json`.

## Build and test

All cargo invocations go through `tools/cargo-low.cmd` (BelowNormal priority):

```bash
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd build --workspace
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd test --workspace --no-fail-fast
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd clippy --workspace --all-targets -- -D warnings
```

`catalog-dump` prints the embedded tool catalog as pretty JSON.
