# penpotter — MCP server for Penpot

penpotter is a Model Context Protocol (MCP) server that drives **Penpot** through
its REST/RPC API alone — no browser, no Penpot plugin, no Penpot MCP bridge. It
exposes 39 tools: the 12 main-API RPCs (teams, projects, files), six semantic
shape tools that read and edit designs through Penpot's change protocol
(`get-file` → `update-file` → read-back), nineteen write tools on the same
protocol (text, pages, shape types, media, properties, structure, snapshot
restore and a generic attribute write), the library reader `penpot_list_library`
and the identity tool `penpotter_info`.

MCP is served over **stdio** (default), **streamable HTTP** and the legacy
**HTTP+SSE** transport; the tool surface is a frozen catalog embedded at compile
time.

## Quick start

```bash
# build (the Rust toolchain is pinned by rust-toolchain.toml)
cargo build --release -p penpotter-mcp-server

# stdio: the transport MCP clients spawn
PENPOTTER_PENPOT_TOKEN=<token> ./target/release/penpotter-mcp-server

# or streamable HTTP on http://127.0.0.1:3004/mcp
PENPOTTER_PENPOT_TOKEN=<token> ./target/release/penpotter-mcp-server --http
```

## Requirements

- **Rust** — stable toolchain pinned to `1.99.1` in `rust-toolchain.toml`;
  `rustup` installs it on the first `cargo` call in the repository.
- **Network access** to the Penpot origin over HTTPS (TLS via rustls — no system
  OpenSSL needed).
- **A Penpot access token** (see [Penpot access token](#penpot-access-token)).
- No database and no state directory: the server is stateless and keeps no
  sessions or files. `PENPOTTER_WORKSPACE_ROOT` is only announced in the ready
  line and the startup report.

## Installation

Build from the repository root:

```bash
cargo build --release -p penpotter-mcp-server
```

On Windows the helper `tools/cargo-low.cmd` runs cargo at BelowNormal process
priority so the machine stays responsive (`tools\cargo-low.cmd build --release
--workspace`); on Linux and macOS call `cargo` directly.

Three binaries are produced:

| Binary | Crate | Purpose |
|---|---|---|
| `penpotter-mcp-server` | `penpotter-mcp-server` | the MCP server (stdio, streamable HTTP, legacy SSE) |
| `catalog-dump` | `penpotter-mcp-server` | prints the embedded frozen tool catalog as pretty JSON |
| `penpotter-spike` | `penpotter-adapter-penpot` | live diagnostics of the Penpot API and change protocol (see the appendix) |

There is no install step: point your MCP client at the binary path, or run the
server from the sources with `cargo run --release -p penpotter-mcp-server --
<flags>`.

## Penpot access token

Every `penpot_*` tool calls the Penpot API with `Authorization: Token <token>`.
Create a personal access token in your Penpot account settings and pass it in
`PENPOTTER_PENPOT_TOKEN`.

- Keep the token out of command lines and shell history: set it in the
  environment or in your MCP client's `env` block.
- The token must consist of printable ASCII characters without spaces
  (`contract.configuration_invalid` otherwise).
- The server starts **without** a token: only the calls fail, with
  `contract.configuration_missing`. The process never refuses to start for a
  missing credential, and the token never appears in errors or diagnostics.

Penpot has two token kinds and the difference matters for self-hosted
instances (source: `backend/src/app/http/access_token.clj` in penpot):

- a **personal access token** needs the `access-tokens` flag on the instance;
- an **MCP token** is issued with the issuer `urn:penpot:mcp-token` and the
  token type `mcp`. It only reaches the RPC routes that opt in
  (`:allow-mcp`, which `/api/rpc/command/…` does) and needs either the `mcp` or
  the `access-tokens` flag.

penpotter sends the token as `Authorization: Token <token>` — the same header
the official Penpot MCP backend client uses — so any token that is accepted on
the command routes works. It also sends `x-client: penpotter` on every
request: Penpot's `client-header-check` middleware answers 403 to a command
call without that header when the `client-header-check-middleware` flag is
enabled.

## Configuration

All settings are environment variables. Empty values count as unset; unparsable
or zero numeric values fall back to their default.

### Penpot connection

| Variable | Default | Role |
|---|---|---|
| `PENPOTTER_PENPOT_TOKEN` | unset | Penpot access token (`Authorization: Token …`); required by every `penpot_*` call |
| `PENPOTTER_PENPOT_BASE_URL` | `https://design.penpot.app` | Penpot origin; endpoints resolve to `<base><prefix><rpc>` |
| `PENPOTTER_PENPOT_PATH_PREFIX` | `/api/rpc/command/` | RPC path prefix below the origin, normalized to `/…/`; `/api/main/methods/` selects the legacy command route |
| `PENPOTTER_PENPOT_TIMEOUT_MS` | `30000` | Penpot HTTP request timeout in milliseconds; a positive number wins and is clamped to 100–120000 |

### Server and transport

| Variable | Default | Role |
|---|---|---|
| `PENPOTTER_TRANSPORT` | `stdio` | `http` selects the streamable-HTTP transport (same as `--http` / `--transport http`) |
| `PENPOTTER_BIND_HOST` | `127.0.0.1` | HTTP bind host; loopback only unless opted in |
| `PENPOTTER_ALLOW_NON_LOOPBACK` | unset | operator opt-in (`1`/`true`/`yes`) for a non-loopback bind host (containers) |
| `PORT` | `3004` | HTTP listen port |
| `PENPOTTER_AUTH_TOKEN` | unset | when set, the HTTP endpoints require `Authorization: Bearer <token>` |
| `PENPOTTER_ALLOWED_HOSTS` | `localhost, 127.0.0.1, [::1]` | comma-separated hostnames allowed in the `Host` and `Origin` headers (no scheme, no port; IPv6 in brackets); `*` allows any hostname |
| `PENPOTTER_WORKSPACE_ROOT` | process cwd | workspace root shown in the ready line and the startup report |
| `KEEP_ALIVE_TIMEOUT_MS` | `65000` | HTTP keep-alive timeout; the headers timeout is this value + 5000 ms |

### Legacy HTTP+SSE transport

| Variable | Default | Role |
|---|---|---|
| `PENPOTTER_SSE_KEEP_ALIVE_MS` | `15000` | keep-alive interval while a session is silent |
| `PENPOTTER_SSE_MAX_SESSIONS` | `32` | maximum concurrent SSE sessions |
| `PENPOTTER_SSE_SESSION_IDLE_MS` | `900000` | idle timeout of one session |
| `PENPOTTER_SSE_SESSION_MAX_LIFETIME_MS` | `28800000` | absolute lifetime of one session |

### Notes

- **Loopback assertion (fail-closed).** The bind host must be `127.0.0.1`, `::1`
  or `localhost`; any other host aborts startup with
  `configuration_invalid: refusing to bind non-loopback host …`. Setting
  `PENPOTTER_ALLOW_NON_LOOPBACK=1` skips the assertion; the startup report then
  shows `"loopbackAssert": false`.
- **Breaking change:** setting `PENPOTTER_BIND_HOST` alone no longer skips the
  assertion. Container deployments that relied on that must also set
  `PENPOTTER_ALLOW_NON_LOOPBACK=1`.

## Starting the server

### stdio (default)

The client spawns the binary and exchanges newline-delimited JSON-RPC on
stdin/stdout. Only protocol frames go to stdout; everything else goes to stderr.

```bash
PENPOTTER_PENPOT_TOKEN=<token> ./target/release/penpotter-mcp-server
```

MCP client configuration (the generic `mcpServers` shape most clients use):

```json
{
  "mcpServers": {
    "penpotter": {
      "command": "/absolute/path/to/penpotter-mcp-server",
      "args": [],
      "env": {
        "PENPOTTER_PENPOT_TOKEN": "<token>"
      }
    }
  }
}
```

Protocol behaviour on stdio: `initialize`, `ping`, `tools/list` and `tools/call`
are answered; notifications are never answered; undecodable input yields
`-32700`, a non-object body or a message without a string `method` yields
`-32600`, unknown methods `-32601`.

The `initialize` answer carries an `instructions` text (`wire::INSTRUCTIONS`, the
same on stdio, streamable HTTP and the legacy SSE transport) that names what the
tool surface offers beyond the first sentence of each tool description: shape
reads are compact by default, `penpot_get_shape` adds text content and typography,
fills/strokes or component-instance flags when `include` names `text`, `fills` or
`component`, and `penpot_list_library` reads colors, typographies, components and
token-set summaries. The catalog descriptions of the three tools point at each
other the same way, so a client that only reads `tools/list` sees the opt-in detail
and the library reader too.

### streamable HTTP

```bash
PENPOTTER_PENPOT_TOKEN=<token> ./target/release/penpotter-mcp-server --http
PENPOTTER_TRANSPORT=http ./target/release/penpotter-mcp-server
./target/release/penpotter-mcp-server --transport http
```

Once the listener is bound the server prints the ready line to **stderr**:

```text
[penpotter] http ready on http://127.0.0.1:3004/mcp (workspace: /path/to/cwd)
```

| Endpoint | Behaviour |
|---|---|
| `POST /mcp` | JSON-RPC: `initialize`, `ping`, `tools/list`, `tools/call` |
| `GET /health` | `{"status":"ok","name":"penpotter","version":"0.1.0"}` (never authenticated) |
| `GET`/`DELETE /mcp` | 405, JSON-RPC error `-32000` "method not allowed (stateless mode)" |
| `GET /sse` | legacy HTTP+SSE: opens a session stream; the first event `endpoint` names `POST /messages?sessionId=<id>` |
| `POST /messages?sessionId=<id>` | legacy HTTP+SSE: acknowledges a JSON-RPC message; its answer arrives on the session stream |

Request rules for `POST /mcp`:

- `Content-Type: application/json` is required (415 otherwise) and `Accept` must
  list both `application/json` and `text/event-stream` (406 otherwise); both
  gates run before the body is parsed.
- A notification is acknowledged with `202 Accepted` and an empty body; batches
  (JSON arrays) are rejected with 400 `-32600`; undecodable JSON yields 400
  `-32700`; a body without a string `method` yields 400 `-32600`.
- The answer is an SSE stream when `Accept` contains `text/event-stream` **and**
  the request carries `_meta.progressToken`; otherwise it is a plain JSON
  response.
- The transport is stateless: an inbound `mcp-session-id` header is echoed,
  never minted.

Bearer auth: with `PENPOTTER_AUTH_TOKEN` set, `/mcp`, `/sse` and `/messages`
require `Authorization: Bearer <token>` (timing-safe digest compare); `/health`
stays open. `/sse` also requires `Accept: text/event-stream` (406 otherwise)
and answers a new session with 503 when `PENPOTTER_SSE_MAX_SESSIONS` is reached.

Host/Origin guard: every route is behind an allowlist that mirrors the official
penpot-mcp `RequestGuard`. The `Host` header must name an allowed hostname
(DNS rebinding protection) and, when present, the `Origin` header must too
(foreign pages); both are compared by hostname only, the port is ignored, and a
request without an `Origin` header (every non-browser MCP client) passes. A
rejected request answers **403** with the JSON-RPC error `-32000` and a message
naming `PENPOTTER_ALLOWED_HOSTS`. The default allowlist is the loopback
hostnames `localhost`, `127.0.0.1` and `[::1]`; a reverse proxy, a container
hostname or a custom `PENPOTTER_BIND_HOST` must be listed in
`PENPOTTER_ALLOWED_HOSTS` (or `*` disables the check). An invalid entry aborts
startup with `fatal:` (entry with scheme or port), and a request without any
`Host` header is rejected like a foreign one.

MCP client configuration for the HTTP transport:

```json
{
  "mcpServers": {
    "penpotter": {
      "type": "http",
      "url": "http://127.0.0.1:3004/mcp",
      "headers": {
        "Authorization": "Bearer <PENPOTTER_AUTH_TOKEN>"
      }
    }
  }
}
```

### Command-line flags

| Flag | Meaning |
|---|---|
| `--http` | select the streamable-HTTP transport |
| `--transport http` / `--transport stdio` | explicit transport; any other value is a fatal startup error |
| `--print-startup-report` | print the startup report as JSON and exit |
| `<catalog-path>` | positional: load the tool catalog from this file instead of the embedded one |

`--transport` wins over `--http` and over `PENPOTTER_TRANSPORT=http`; the default
is stdio. The startup report contains the transport, the endpoint paths, bind
host/port and `loopbackAssert`, the keep-alive settings, the ready line, the
`/health` payload and the env-contract inventory (variable, role, default,
source).

Startup failures print `fatal: <reason>` to stderr and exit with code 1: an
invalid `--transport`, a refused non-loopback bind host, an unreadable or invalid
catalog file, an out-of-range `PORT` or a failing `bind`.

## Tools

| Tool | Penpot RPC | Arguments (camelCase) |
|---|---|---|
| `penpotter_info` | — | none; returns server name, version and transport |
| `penpot_get_teams` | `get-teams` | none |
| `penpot_get_projects` | `get-projects` | `teamId` (required) |
| `penpot_get_project_files` | `get-project-files` | `projectId` (required) |
| `penpot_get_file` | `get-file` | `fileId` (required) |
| `penpot_search_files` | `search-files` | `teamId` (required), `searchTerm` (optional) |
| `penpot_create_project` | `create-project` | `teamId`, `name` (required) |
| `penpot_rename_project` | `rename-project` | `projectId`, `name` (required) |
| `penpot_delete_project` | `delete-project` | `projectId` (required) |
| `penpot_create_file` | `create-file` | `projectId`, `name` (required), `isShared` (optional boolean) |
| `penpot_rename_file` | `rename-file` | `fileId`, `name` (required) |
| `penpot_duplicate_file` | `duplicate-file` | `fileId` (required) |
| `penpot_delete_file` | `delete-file` | `fileId` (required) |
| `penpot_list_shapes` | `get-file` (projection) | `fileId` (required), `pageId`, `type`, `nameContains`, `limit` (optional) |
| `penpot_get_shape` | `get-file` (projection) | `fileId`, `shapeId` (required), `include` (optional: `text`, `fills`, `component`) |
| `penpot_rename_shape` | `get-file` → `update-file` (`mod-obj`) → `get-file` | `fileId`, `shapeId`, `name` (required) |
| `penpot_create_rect` | `get-file` → `update-file` (`add-obj`) → `get-file` | `fileId`, `name`, `x`, `y`, `width`, `height` (required), `pageId`, `frameId` (optional) |
| `penpot_set_shape_geometry` | `get-file` → `update-file` (`mod-obj`, Transit) → `get-file` | `fileId`, `shapeId` (required), `x`, `y`, `width`, `height` (at least one required, and a value must differ from the stored box) |
| `penpot_delete_shape` | `get-file` → `update-file` (`del-obj`) → `get-file` | `fileId`, `shapeId` (required), `pageId` (optional consistency check), `recursive` (optional, default `false`) |
| `penpot_list_library` | `get-file` (projection) | `fileId` (required), `include` (optional: `colors`, `typographies`, `components`, `tokens`), `limit` (optional, default 50, max 200 per section) |
| `penpot_set_shape_text` | `get-file` → `update-file` (`mod-obj` set `content`) → `get-file` | `fileId`, `shapeId`, `text` (required) |
| `penpot_create_text` | `get-file` → `update-file` (`add-obj`) → `get-file` | `fileId`, `name`, `text`, `x`, `y`, `width`, `height` (required), `pageId`, `frameId` (optional) |
| `penpot_set_shape_typography` | `get-file` → `update-file` (`mod-obj` set `content`) → `get-file` | `fileId`, `shapeId` (required) plus at least one of the ten typography keys (`fontFamily`, `fontId`, `fontSize`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`, `textTransform`, `textDecoration`) |
| `penpot_create_page` | `get-file` → `update-file` (`add-page`) → `get-file` | `fileId`, `name` (required) |
| `penpot_rename_page` | `get-file` → `update-file` (`mod-page`) → `get-file` | `fileId`, `pageId`, `name` (required) |
| `penpot_delete_page` | `get-file` → `update-file` (`del-page`) → `get-file` | `fileId`, `pageId` (required), `recursive` (optional, default `false`) |
| `penpot_duplicate_page` | `get-file` → `update-file` (`add-page` + cloned `add-obj`) → `get-file` | `fileId`, `pageId` (required), `name` (optional) |
| `penpot_create_frame` | `get-file` → `update-file` (`add-obj`) → `get-file` | `fileId`, `name`, `x`, `y`, `width`, `height` (required), `pageId`, `frameId` (optional) |
| `penpot_create_ellipse` | `get-file` → `update-file` (`add-obj`) → `get-file` | `fileId`, `name`, `x`, `y`, `width`, `height` (required), `pageId`, `frameId` (optional) |
| `penpot_create_path` | `get-file` → `update-file` (`add-obj`, type `path`) → `get-file` | `fileId`, `name`, `path`, `x`, `y`, `width`, `height` (required), `pageId`, `frameId` (optional) |
| `penpot_create_group` | `get-file` → `update-file` (`add-obj` group) → reparent (`mov-objects`, Transit) → `get-file` | `fileId`, `name`, `shapeIds` (required, at least two shapes of one parent) |
| `penpot_create_image` | `get-file` → `upload-file-media-object` (multipart) → `update-file` (`add-obj` with an image fill) → `get-file` | `fileId`, `name`, `data` (base64), `x`, `y`, `width`, `height` (required), `mimeType`, `pageId`, `frameId` (optional) |
| `penpot_move_shape` | `get-file` → `update-file` (`mov-objects`, Transit) → `get-file` | `fileId`, `shapeId`, `parentId` (required), `index` (optional) |
| `penpot_set_shape_rotation` | `get-file` → `update-file` (`mod-obj`, Transit) → `get-file` | `fileId`, `shapeId`, `rotation` (required, degrees) |
| `penpot_set_shape_fills` | `get-file` → `update-file` (`mod-obj` set `fills`/`strokes`; Transit when a keyword-typed enum is named) → `get-file` | `fileId`, `shapeId` (required), `fills`, `strokes` (optional, at least one list of fill/stroke maps; `[]` clears) |
| `penpot_set_shape_properties` | `get-file` → `update-file` (`mod-obj`) → `get-file` | `fileId`, `shapeId` (required) plus at least one of `opacity` (0–1), `hidden`, `locked`, `blendMode` |
| `penpot_duplicate_shape` | `get-file` → `update-file` (one `add-obj` per copied object, one call) → `get-file` | `fileId`, `shapeId` (required), `name` (optional; the copy of the root shape) |
| `penpot_restore_snapshot` | `get-file` → `restore-file-snapshot` → `get-file` | `fileId`, `snapshotId` (required) |
| `penpot_set_shape_attr` | `get-file` → `update-file` (`mod-obj` set) → `get-file` | `fileId`, `shapeId`, `attr`, `value` (required) |

Each RPC tool posts to `<base>/api/rpc/command/<rpc>` with a kebab-case JSON body
(`team-id`, `file-id`, `project-id`, `search-term`, `is-shared`) and the
`Authorization: Token <token>` header. Unknown arguments are rejected with
`contract.invalid_arguments`; a `name` must be 1–250 characters (Penpot's own
`name` schema); a blank optional `searchTerm` counts as absent. The seven
`penpot_create_*` / `penpot_rename_*` / `penpot_duplicate_*` /
`penpot_delete_*` tools mutate Penpot state; the remaining RPC tools are reads.
A successful answer is returned verbatim as JSON text.

The six shape tools are *composite*: they read the file (`get-file`), project a
bounded result and never return the raw file — a design file carries thousands
of shapes. `penpot_list_shapes` answers
`{fileId, revn, pages, totalShapes, matched, returned, truncated, shapes:[{id,type,name,pageId}]}`
and `penpot_get_shape` answers one shape's identity, placement, box and
`selrect` — plus, when the caller names it in `include`, the extra detail:
`text` (the paragraph texts joined by newlines, the paragraph count, a bound of
2000 characters with `textTruncated`, and the typography of the first
paragraph), `fills` (`fills` and `strokes` as stored) or `component` (the
instance flags `componentRoot`, `componentId`, `componentFile`, `componentPath`
and `mainInstance`). A shape without a content tree answers `text: null`; `fills` and `strokes`
answer the stored list (`[]` when the shape has none) and `null` only when the
shape object carries no such attribute, and the five `component` keys are
`null` when the shape is part of no component. An unknown include value is rejected
before the file is read, and `include: []` counts as an omitted selector (the
compact projection). A write sends
one `update-file` change against the revision just read
and then reads the file back: `penpot_rename_shape` answers
`{…, name, observedName, verified, revnBefore, revnAfter}`, `penpot_create_rect`
puts the rectangle into the given page and frame (default: the first page and
its root frame, the nil UUID) and refuses a `frameId` that belongs to another
page; it answers `{…, shapeId, pageId, frameId, verified, revnBefore,
revnAfter}`. A malformed `get-file` answer is reported as `upstream.protocol`
rather than "shape not in file".

Geometry (`penpot_set_shape_geometry`) moves or resizes one unrotated leaf shape
with a **Transit-encoded** (`application/transit+json` body, JSON answer)
`mod-obj` change — the protocol Penpot's frontend speaks and the only way that
change can carry `selrect` and `points`: the stored geometry is
typed as `Rect`/`Point` records (`rect?` is `(instance? Rect o)`), which a plain
JSON map never is. A JSON body is rejected with HTTP 500 `assertion` ("invalid
shape found"), and the scalars `x`/`y`/`width`/`height` alone are accepted but
leave `selrect` and `points` stale. The change therefore sets the box, the
`Rect` record (`~#rect`) and the four `Point` records (`~#point`) in one
`mod-obj`; the answer reports `verified` from the read-back. Rotated shapes and
containers (frames, groups) are rejected.

Deleting (`penpot_delete_shape`) sends one `del-obj` change and verifies the
removal by reading the file back: `{…, previousName, kind, deletedShapes,
remaining, verified, revnBefore, revnAfter}`. Penpot's `delete-shape` removes
the shape together with all its descendants and unlinks it from its parent, so
a container goes with the same single change — but only when the caller passes
`recursive: true`; without it a container (`frame`, `group`, `bool`) or any
shape with descendants is refused with a message naming `recursive`. The
descendants are the ids in the `shapes` lists of the page — the same walk
Penpot's `delete-shape` does (`get-children-ids`); a child that only points at
its parent by `parentId` is not part of it. The page's root frame (the
nil-UUID frame, or the page id) can never be deleted.

Library metadata (`penpot_list_library`) is the bounded read of what the file
carries beside its shapes: `colors` (`id`, `name`, `path`, `color`, `opacity`),
`typographies` (`id`, `name`, `path` and the font attributes), `components`
(`id`, `name`, `path`) and `tokens` (`tokensStatus` as stored plus one summary
line per token set — type, set and item count; the token values stay in the
file). Every section reports `count`, `returned`, `truncated` and `items`, and
`limit` (default 50, max 200) bounds each requested section. `include` selects
the sections (default: all four; an empty list counts as omitted). A section
the file answer does not carry is empty rather than an error — Penpot omits
`data.typographies` in files without typographies — and an unexpected
`data.tokensLib` layout yields fewer token sets instead of failing the answer
(the token library layout is not yet verified against a live file). Like the
shape reads, the tool needs one `get-file` call.

The fourteen write tools share the contract of the shape writes: one `get-file`
read, one `update-file` change against that revision, one read-back, and an
answer carrying `verified`, `revnBefore` and `revnAfter`.

- **Text** — `penpot_set_shape_text` replaces the text of a text shape
  (`mod-obj` set `content`): one paragraph per line, the shape's existing
  typography carried over, the empty string clears the text.
  `penpot_create_text` adds a text shape whose content tree carries the default
  typography (`sourcesanspro`, 14, 400, normal, 1.2, 0, left, none, none);
  `penpot_set_shape_typography` writes the named typography keys onto every
  paragraph of the existing tree. `penpot_set_shape_text` carries the typography
  of each existing paragraph onto the matching line (a new line takes the last
  paragraph's style). The two tools that address an existing shape refuse a
  shape whose type is not `text`; the read-back text is compared as a whole,
  the paragraphs joined by newlines.
- **Pages** — `penpot_create_page` (`add-page`), `penpot_rename_page`
  (`mod-page`), `penpot_delete_page` (`del-page`) and `penpot_duplicate_page`
  (`add-page` plus one cloned `add-obj` per object, parents before children,
  every id fresh, `parentId`/`frameId`/`shapes`/`pageId` remapped; the page's
  own root frame is not copied and every reference to it points at the new
  page's root frame). A parent cycle is refused, a page delete refuses the
  file's only page, and a page that still holds shapes beyond its root frame
  needs `recursive: true`.
- **Shape types** — `penpot_create_frame` (`type: frame` with an empty `shapes`
  list) and `penpot_create_ellipse` (`type: circle`) are the live-proven
  rectangle object with another type; placement, the non-positive size refusal
  and the read-back match `penpot_create_rect`. Penpot's shape schema names the
  ellipse type `circle` — an object with `type: ellipse` is refused with
  `params-validation` (checked live against the deployment).
- **Properties** — `penpot_set_shape_fills` writes `fills` and/or `strokes` in
  one change (`[]` clears a list); `penpot_set_shape_properties` writes
  `opacity` (0–1), `hidden`, `locked` and `blendMode` (one of Penpot's sixteen
  blend modes) in one change. Both refuse the page's root frame as the target
  and a call that names no property. Fill and stroke maps are passed through as
  given and compared in Penpot's stored form (camelCase: `fillColor`,
  `strokeOpacity`), so a kebab-case alias (`fill-color`) that Penpot accepts
  still verifies. A fill or stroke that names a keyword-typed enum is sent as
  a Transit body — Penpot types those values as keywords (`:inner`,
  `:dashed`), which a JSON body cannot carry. The keyword-typed attributes
  and their allowed values are the ones of Penpot's own schema (`StrokeAttrs`
  / `FillAttrs`, read from the live malli `explain`): `stroke-alignment`
  (`center`, `inner`, `outer`), `stroke-style` (`solid`, `mixed`, `dashed`,
  `dotted`), `stroke-cap-start` and `stroke-cap-end` (`line-arrow`,
  `diamond-marker`, `round`, `triangle-arrow`, `square`, `circle-marker`,
  `square-marker`, `null`), and the `type` of `fill-color-gradient` /
  `stroke-color-gradient` (`linear`, `radial`). A value outside those sets is
  refused locally with `contract.invalid_arguments` before any request.
- **Shape types (path, group)** — `penpot_create_path` sends the path as a
  content string in Penpot's SVG path syntax (absolute page coordinates);
  Penpot parses it and stores the normalized form, so the read-back checks the
  type, the box and a non-empty stored content. `penpot_create_group` adds a
  group object whose box is the union of the children's boxes in its parent
  (one `add-obj` with `parent-id`/`frame-id`) and reparents the children into
  it with one Transit `mov-objects` change (`parent-id`, `shapes` as `~u`
  codes); the children must share one parent.
- **Media** — `penpot_create_image` decodes the base64 image (standard or
  url-safe alphabet, whitespace ignored, at most 4 MiB), uploads it through
  `upload-file-media-object` (a `multipart/form-data` body: `file-id`,
  `is-local`, `name` and the file part `content`) and adds a rectangle whose
  single fill names the uploaded media object (`fill-image` with the media id,
  name, size, media type and `keep-aspect-ratio`). The image upload runs before
  the `update-file`: a failure afterwards leaves the uploaded media object
  behind in the file (no rollback) — acceptable, the media is unreferenced.
- **Structure** — `penpot_duplicate_shape` copies the shape and its whole
  subtree in **one** `update-file` call: one `add-obj` per object, parents
  before their children, every id fresh and `parentId`/`frameId`/`shapes`
  remapped, and each change carries the copy's final `parent-id` and
  `frame-id` as well as its final `shapes` list. Penpot sets the stored parent
  from those change fields and registers the copy in that parent's `shapes`
  list, so the nesting is complete in the same call (a parent added earlier in
  the vector exists already; a leaf inside a group lands in the group's list).
  The answer reports `updateCalls: 1`; the copy of the root shape carries
  `name` (default `"<name> copy"`). `penpot_move_shape` sends one
  Transit-encoded `mov-objects` change (`parent-id`, `shapes` as `~u` codes,
  and `index` when given) and verifies the stored `parentId`, the new parent's
  list (at `index`) and the old parent's list without the shape. An `index`
  beyond the parent's insertion slots (its children, minus the moved shape
  when it already lives there) is refused with `contract.invalid_arguments`
  before any write. A
  JSON-encoded `mov-objects` change is accepted by the deployment without any
  effect — only the Transit form reparents. The page's root frame is refused
  as the shape to move; a shape cannot become its own parent, a descendant of
  the shape is refused as the new parent and the new parent must be a frame,
  group or bool (moving a shape to the page's root frame is the "send to top
  level" move). Component boundaries follow Penpot's own move gate
  (`valid-move?`, proved live 2026-12-31 on a scratch component whose main,
  instance and child were created through the change protocol): a component
  main, an instance root and a plain shape move between plain parents, and a
  plain shape can move into a component main. A move whose origin or target
  parent is inside a component copy (`shapeRef`), and a move that would nest a
  component inside itself (a copy of a component under that component's main),
  are skipped silently by Penpot, and both are refused with
  `contract.invalid_arguments` before any write, as is `penpot_create_group`
  for shapes inside a copy. `penpot_duplicate_shape` of an instance root keeps
  the component link on the copies (another instance of the same component);
  copying a shape that is merely inside a copy detaches the copy (drops
  `shapeRef`, `touched` and the component attributes, like Penpot's
  `detach-shape`); the main instance of a component is refused because
  duplicating it in Penpot's UI creates a new component.
  "Batch" is how the tools above already write: one change
  with several `set` operations, or several `add-obj` changes — there is no
  raw multi-change tool.
- **Rotation** — `penpot_set_shape_rotation` writes the angle together with
  the geometry Penpot stores for a rotated shape in one Transit change: the
  `rotation` normalized to `[0, 360)` (`(mod rotation 360)`), the relative
  rotation matrix as `transform` (`a = cos, b = sin, c = -sin, d = cos`,
  `e = f = 0`) and its inverse as `transform-inverse`, the four corners rotated
  clockwise (screen coordinates) about the box centre as `points`, and the
  shape's own box (its unrotated width and height around the same centre,
  which is the shape's existing `selrect`) as `selrect`. That is Penpot's own
  convention (`apply-transform` / `calculate-selrect` / `calculate-transform`:
  the renderer applies `transform` around the shape centre, so it carries no
  translation). Penpot recomputes none of them on a `mod-obj`. Only a leaf
  shape can be rotated: a container's children would keep stale geometry, so a
  shape with children is refused, and `penpot_set_shape_geometry` keeps
  refusing a rotated shape.
- **History** — `penpot_restore_snapshot` sends `restore-file-snapshot` and
  reports the revision, page count and shape count before and after plus
  `verified` — which only means the revision moved forward, not that the
  restored content equals the snapshot.
- **Generic attribute** — `penpot_set_shape_attr` sets one attribute named by
  the caller to any JSON value (`mod-obj` set). The identity and structure
  attributes `id`, `type`, `pageId` (and `page-id`) and `shapes` (the children
  list) are refused — writing them would corrupt the object graph — and so are
  the record-typed `selrect` and `points` (only a Transit body carries those,
  see `penpot_set_shape_geometry`). Writing a box attribute (`x`, `y`, `width`,
  `height`) leaves `selrect` and `points` stale, and moving a shape by setting
  `parentId`/`frameId` does not repair the parents' `shapes` lists.

The live run against the deployment (2026-12-30 and 2026-12-31, scratch file
`e7772416-…`, snapshot `48990264-…` restored afterwards) exercised every tool
of this round: path, group, image (multipart upload), rotation, move, subtree
clone, the keyword-typed stroke and gradient fills and the snapshot restore —
all answered `verified: true`. A component (main instance, copy and child
built through the change protocol) then exercised the component boundaries:
a frame inside a frame, an instance root moved between plain frames and a
cloned instance answered `verified: true`; moves into a copy, out of a copy
and a copy under its own main were proven to be silent no-ops of Penpot
(`valid-move?`), and duplicating a component main was proven to fail with a
bare `referential-integrity` error — the tools now refuse those before any
write. Payload lessons baked in: reparenting is one
**Transit-encoded** `mov-objects` change (a JSON-encoded change is accepted
but has no effect, and a JSON string is not a UUID to Penpot's validator); a
cloned subtree travels parents-first in **one** `update-file` call because
every `add-obj` names its final `parent-id`/`frame-id` and `shapes` list
(Penpot sets the stored parent from the change fields, overriding the object
map's `parentId`); and the rotation geometry follows Penpot's own transform
pipeline (relative matrix, rotated corners, own box as `selrect`), so a shape
rotated by the tool is stored exactly like a UI rotation. A visual confirmation
in the Penpot canvas was not possible in that session (no Penpot MCP plugin
session was connected); the convention was taken from Penpot's source and
proven by the read-back.

The frozen catalog lives in `test-fixtures/tool-catalog.json` and is the same
file the server embeds at compile time (`registration::CATALOG_JSON`), so the
served `tools/list` projection *is* the published fixture (39 tools). Tests
assert that the served projection equals the fixture, that the catalog names
equal `PenpotCommand::ALL` plus `penpotter_info` plus every module of the
composite registry (`registry::tool_names`), and that every advertised
`inputSchema` matches what the argument mapper accepts (properties, required
keys, `name` limits, enum values).

## Error contract

| Code | When |
|---|---|
| `contract.configuration_missing` | `PENPOTTER_PENPOT_TOKEN` is unset |
| `contract.configuration_invalid` | a token that cannot be sent in an HTTP header |
| `contract.invalid_arguments` | unknown or missing argument, invalid value, unknown shape/page |
| `contract.unsupported_function` | unknown tool name |
| `upstream.unauthorized` | Penpot answered 401/403 |
| `upstream.transport_unavailable` | the host could not be reached (connection failure) or no HTTPS client is wired |
| `upstream.error` | any other non-2xx, an undecodable or oversized (above 8 MiB) success body, or a redirected answer; 5xx, 429 and transport timeouts are retryable — such tool-result texts end with ` (retryable)` |
| `upstream.protocol` | a 2xx answer whose shape is unreadable, e.g. a malformed `get-file` body |

Every failed tool call is an MCP tool result with `isError: true`; the message
carries the endpoint URL but never the token.

## Health and observability

- `GET /health` returns the service identity (unauthenticated).
- `penpotter_info` returns server name, version and transport.
- The ready line names the bound endpoint and workspace root.
- If the HTTPS client cannot be constructed the process still starts and writes
  a warning to stderr; the `penpot_*` tools then answer
  `upstream.transport_unavailable`.
- `--print-startup-report` prints the full startup configuration as JSON.

## Architecture

```text
crates/
  penpotter-core/           ports: ToolDispatcher, ToolCatalog, ProgressSink*, PenpotterError
  penpotter-adapter-penpot/ Penpot REST API mapping behind the PenpotHttp port
  penpotter-mcp-server/     protocol layer: wire, stdio, http (+auth/media/progress), sse, startup, registration, routing
```

Crate direction: `penpotter-mcp-server` (composition root) → `penpotter-core`
(ports) and `penpotter-adapter-penpot` (adapter) → `penpotter-core`. The adapter
never opens a socket in its mapping code: the HTTP client sits behind the
`PenpotHttp` port. `ReqwestTransport` (blocking reqwest, rustls, 30 s default
timeout, redirects disabled, response capped at 8 MiB) is the wired
implementation; the composition root falls back to `UnavailableTransport` when
the client cannot be constructed.

## Development

Cargo invocations from agent threads go through `tools/cargo-low.cmd`
(BelowNormal priority, Windows); elsewhere use `cargo` directly with the same
arguments:

```bash
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd build --workspace
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd test --workspace --no-fail-fast
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd clippy --workspace --all-targets -- -D warnings
```

`catalog-dump` prints the embedded tool catalog as pretty JSON; the catalog
fixture (`test-fixtures/tool-catalog.json`) is the single source of truth and is
checked against the adapter by the mapper drift tests.

## Appendix: penpotter-spike diagnostics

`penpotter-spike` drives the same adapter from the command line to prove that a
file can be read and changed through the RPC API alone (`get-file` →
`update-file` → read back) and to inspect a live deployment. It uses the same
environment variables as the server (`PENPOTTER_PENPOT_TOKEN` is required).
Subcommands are positional, so a sandbox network allowlist can cover `program` +
`subcommand`:

| Subcommand | Purpose |
|---|---|
| `probe` | which RPC path prefix answers |
| `probe-rpcs` | empty bodies: which parameters Penpot names as missing |
| `probe-history` | empty bodies: which file-history RPC names exist |
| `probe-shapes [file-id]` | candidate RPC bodies with random UUIDs (validation only); with a file id also candidate `add-obj` changes |
| `inspect <file-id>` | structure inventory of a `get-file` answer |
| `shapes <file-id>` | list addressable shapes (id, type, name, page) |
| `read <file-id>` | revision, pages and the shape a change would address |
| `rename <file-id> <name>` | one `mod-obj` set(name) change plus read-back verification |
| `create-rect <file-id>` | one `add-obj` rectangle: create, read back, remove (scratch file only) |
| `list-shapes <file-id>` | `penpot_list_shapes` through the tool layer (read-only) |
| `get-shape <file-id> <shape-id>` | `penpot_get_shape` through the tool layer (read-only) |
| `list-library <file-id>` | `penpot_list_library` through the tool layer (read-only) |
| `add-rect <file-id> <name> <x> <y> <width> <height>` | `penpot_create_rect` through the tool layer |
| `rename-shape <file-id> <shape-id> <name>` | `penpot_rename_shape` through the tool layer |
| `set-geometry <file-id> <shape-id> <key>=<value> ...` | `penpot_set_shape_geometry` (`x`, `y`, `width`, `height`) |
| `delete-shape <file-id> <shape-id> [recursive]` | `penpot_delete_shape` through the tool layer |
| `make-probe-frame <file-id>` | add a probe frame with one child rect (scratch file only, fixture for a recursive delete) |
| `raw-shape <file-id> <shape-id>` | the stored object of one shape |
| `set-attr <file-id> <shape-id> <attr>=<json> ...` | one `mod-obj` with one `set` per argument (diagnostic, sends whatever it is given) |
| `snapshots <file-id>` | saved versions (`get-file-snapshots`, read-only) |
| `snapshot <file-id> <snapshot-id>` | summarize one saved version (`get-file-snapshot`, read-only) |
| `snapshot-params <file-id>` | `restore-file-snapshot` with only the file id (validation) |
| `restore-snapshot <file-id> <snapshot-id>` | restore a saved version and read the file back |
| `transit-tags <file-id>` | the record tags Penpot's Transit writer emits (read-only) |
| `transit-probe <file-id> <shape-id> <rect-tag> <point-tag>` | one Transit geometry change with explicit tags |
| `reg-probe <file-id> <shape-id>` | `mod-obj` x/y/width/height followed by `reg-objects` |

### Live findings (design.penpot.app, verified)

- **Path prefix:** `/api/rpc/command/<rpc>` answers; the legacy command route
  is `/api/main/methods/<rpc>` (the adapter's `LEGACY_PATH_PREFIX`). The
  adapter defaults to `/api/rpc/command/`.
- **Content negotiation:** the API supports `application/json` and
  `application/transit+json`; **transit is the default**. The transport sends
  `Accept: application/json`, otherwise Penpot answers Transit-encoded bodies.
  Several writes send a Transit request body: geometry (`~#rect`, `~#point` —
  `transit-tags` lists the tags), rotation (`~#matrix`), `mov-objects` and
  keyword-typed fills/strokes.
- **RPC body keys** (from Penpot's own `params-validation`):

| RPC | keys |
|---|---|
| `get-file` | `id` |
| `get-project-files` | `project-id` |
| `get-projects` | `team-id` |
| `get-teams` | — (empty body) |
| `search-files` | `team-id`, optional `search-term` |
| `create-file` | `name`, `project-id`, optional `is-shared` |
| `rename-file` | `name`, `id` |
| `duplicate-file` | `file-id` |
| `delete-file` | `id` |
| `create-project` | `team-id`, `name` |
| `rename-project` | `name`, `id` |
| `delete-project` | `id` |
| `update-file` | `id`, `session-id`, `revn`, `vern`, `changes` |
| `get-file-snapshots` | `file-id` |
| `get-file-snapshot` | `file-id`, `id` |
| `restore-file-snapshot` | `file-id`, `id` |

- **Change protocol:** `update-file` applies a `changes` vector against the
  `revn`/`vern` just read plus a `session-id` (UUID v4); it answers without a
  revision, so every write is verified by reading the file back. Changes are
  validated before file state is looked at — a change naming a non-existent page
  can still bump the revision. **Point write probes at a scratch file only.**
- **Answer shapes:** pages live in `data.pagesIndex` (camelCase object keyed by
  page id) while `data.pages` holds page ids; shapes come back in camelCase
  (`frameId`, `parentId`, `pageId`, `transformInverse`). The parser accepts
  `pagesIndex`, `pages-index` and an array of page objects.
- **`add-obj`** requires the full object map: `x`, `y`, `width`, `height`,
  `selrect` (`x`, `y`, `width`, `height`, `x1`, `y1`, `x2`, `y2`), `points`,
  `transform`, `transform-inverse`. The change's own `frame-id` (and optional
  `parent-id`, default `frame-id`) wins over the object map's `parentId`: it
  becomes the stored `parentId`/`frameId` and the id is appended to that
  parent's `shapes` list.
- **`mov-objects`** only reparents in its **Transit** form (keyword `:type`,
  `:parent-id` and `:shapes` as `~u` codes, optional `:index`); the JSON form
  is accepted with no effect.
- **File history:** `restore-file-snapshot` restores a saved version (HTTP 204),
  starts a new revision and sets a fresh `vern`; read the file back to see the
  restored content. `restore-file-version` / `get-file-versions` do not exist.
- **Geometry records:** `selrect` and `points` are typed records; only a
  Transit-encoded body with the short tags `rect`/`point` is accepted.

## License

MIT — see `LICENSE`.
