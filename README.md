# penpotter — penpotter MCP server

MCP server for the Penpot REST API (v2.17). The server speaks MCP over stdio,
streamable HTTP and the legacy HTTP+SSE transport, serves a frozen tool catalog
and dispatches every `tools/call` through the `penpotter_core::ToolDispatcher`
port.

## Layout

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
implementation; the composition root falls back to `UnavailableTransport`
(which reports `upstream.transport_unavailable`) when the client cannot be
constructed.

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
| `penpot_get_shape` | `get-file` (projection) | `fileId`, `shapeId` (required) |
| `penpot_rename_shape` | `get-file` → `update-file` (`mod-obj`) → `get-file` | `fileId`, `shapeId`, `name` (required) |
| `penpot_create_rect` | `get-file` → `update-file` (`add-obj`) → `get-file` | `fileId`, `name`, `x`, `y`, `width`, `height` (required), `pageId`, `frameId` (optional) |
| `penpot_set_shape_geometry` | `get-file` → `update-file` (`mod-obj`, Transit) → `get-file` | `fileId`, `shapeId` (required), `x`, `y`, `width`, `height` (at least one required, and a value must differ from the stored box) |

Each Penpot tool posts to `<base>/api/rpc/command/<rpc>` with a kebab-case JSON body
(`team-id`, `file-id`, `project-id`, `search-term`, `is-shared`) and the
`Authorization: Token <token>` header. Unknown arguments are rejected with
`contract.invalid_arguments`; a `name` must be 1-250 characters (Penpot's own
`name` schema); a blank optional `searchTerm` counts as absent. The seven
`penpot_create_*` / `penpot_rename_*` / `penpot_duplicate_*` /
`penpot_delete_*` tools mutate Penpot state; the remaining tools are reads. A
successful answer is returned verbatim as JSON text.

The five shape tools are *composite*: they read the file (`get-file`), project a
bounded result and never return the raw file — a design file carries thousands
of shapes. `penpot_list_shapes` answers `{fileId, revn, pages, totalShapes,
matched, returned, truncated, shapes:[{id,type,name,pageId}]}` and
`penpot_get_shape` answers one shape's identity, placement, box and `selrect`.
A write sends one `update-file` change against the revision just read and then
reads the file back: `penpot_rename_shape` answers `{…, name, observedName,
verified, revnBefore, revnAfter}`, `penpot_create_rect` puts the rectangle into
the given page and frame (default: the first page and its root frame, the nil
UUID) and answers `{…, shapeId, pageId, frameId, verified, revnBefore,
revnAfter}`.

Geometry (`penpot_set_shape_geometry`) moves or resizes one unrotated leaf
shape and is the one write that is **Transit-encoded** (`application/transit+json`
body, JSON answer): that is the protocol Penpot's frontend speaks and the only
way a `mod-obj` change can carry `selrect` and `points` — the stored geometry is
typed as `Rect`/`Point` records (`rect?` is `(instance? Rect o)`), which a plain
JSON map never is. A JSON body is rejected with HTTP 500 `assertion` ("invalid
shape found"), and the scalars `x`/`y`/`width`/`height` alone are accepted but
leave `selrect` and `points` stale. The change therefore sets the box, the
`Rect` record (`~#rect`) and the four `Point` records (`~#point`) in one
`mod-obj`; the answer reports `verified` from the read-back. Rotated shapes and
containers (frames, groups) are rejected. A malformed `get-file` answer is reported as
`upstream.protocol` rather than \"shape not in file\", and `penpot_create_rect`
refuses a `frameId` that belongs to another page.

Errors map onto contract codes: `upstream.unauthorized` (401/403),
`upstream.error` (other non-2xx, non-JSON success bodies, oversized or
redirected answers; 5xx, 429 and transport timeouts are retryable — such
tool-result texts end with ` (retryable)`), `upstream.transport_unavailable`
(host unreachable or no client), `contract.configuration_missing` (no token) and
`contract.configuration_invalid` (a token that cannot be sent in an HTTP
header).

The frozen catalog lives in `test-fixtures/tool-catalog.json` and is the same
file the server embeds at compile time (`registration::CATALOG_JSON`), so the
served `tools/list` projection *is* the published fixture. Tests assert the
served projection equals the fixture, that the catalog names equal
`PenpotCommand::ALL` plus `penpotter_info` and the five shape tools, and that each advertised
`inputSchema` matches what the argument mapper accepts (properties, required
keys, `name` limits).

## Transports

- **stdio** (default): newline-delimited JSON-RPC; `initialize`, `ping`,
  `tools/list`, `tools/call`; notifications stay unanswered; undecodable input
  yields `-32700`, a non-object body or a message without a string `method`
  yields `-32600` (same as HTTP), unknown methods `-32601`.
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

`--transport` accepts `http` or `stdio`; any other value is a fatal startup
error.

Bearer auth: set `PENPOTTER_AUTH_TOKEN` and every HTTP endpoint requires
`Authorization: Bearer <token>` (timing-safe digest compare).

## Configuration

| Variable | Default | Role |
|---|---|---|
| `PENPOTTER_PENPOT_TOKEN` | unset | Penpot access token (`Authorization: Token …`); required for every `penpot_*` call; ASCII without spaces/control characters |
| `PENPOTTER_PENPOT_BASE_URL` | `https://design.penpot.app` | Penpot origin override |
| `PENPOTTER_PENPOT_PATH_PREFIX` | `/api/rpc/command/` | RPC path prefix below the origin (normalized to `/…/`); set `/api/main/` for deployments that only serve the legacy route |
| `PENPOTTER_PENPOT_TIMEOUT_MS` | `30000` | Penpot HTTP request timeout in milliseconds; a positive number wins, clamped to 100-120000 ms |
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

**Breaking change:** before this release, setting `PENPOTTER_BIND_HOST` alone
skipped the loopback assertion. Container deployments that relied on that must
now also set `PENPOTTER_ALLOW_NON_LOOPBACK=1`.

`--print-startup-report` prints the startup report (transport, endpoints, bind,
keep-alive, ready line, health payload, env inventory) using the transport that
was actually selected; the pinned copy lives in
`crates/penpotter-mcp-server/tests/compat/startup-report.json`.

## Build and test

All cargo invocations go through `tools/cargo-low.cmd` (BelowNormal priority):

```bash
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd build --workspace
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd test --workspace --no-fail-fast
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd clippy --workspace --all-targets -- -D warnings
```

`catalog-dump` prints the embedded tool catalog as pretty JSON.

## Change-protocol spike

`penpotter-spike` proves that a file can be read and changed through the RPC API
alone (no browser, no plugin, no Penpot MCP bridge):

```bash
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike probe
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike read <file-id>
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike rename <file-id> "Spike Rectangle"
```

`inspect <file-id>` dumps the structure inventory of a `get-file` answer
(typed keys, first entries) and `shapes <file-id>` lists the addressable
shapes (id, type, name, page). A live Penpot 2.17/2.20 answer carries the pages
under `data.pagesIndex` (camelCase) and the page ids in `data.pages`; the parser
accepts `pagesIndex`, `pages-index` and an array of page objects.

`probe` calls `get-teams` once per known path prefix (`/api/rpc/command/` and
`/api/main/`) and prints the HTTP status, so a 404 immediately shows which route
the deployment serves. `read <file-id>` alone is read-only (revision, pages, first
editable shape); `rename <file-id> <name>` sends one `update-file` with a single `mod-obj`
`set` operation and verifies the result by reading the file back.

`probe-shapes` sends the adapter's own candidate bodies with random UUIDs to
every RPC (nothing can be found or modified) and reports whether Penpot's
validation accepted the key set. `inspect <file-id>` prints the structure
inventory of a `get-file` answer (keys and types of top-level, `data`, and the
first entry of every collection) — used when a deployment's answer shape
differs from the expected one.

Observed on design.penpot.app (2026-12-28): `data.pages` is an array of page
**ids**, not of page objects, and the pages themselves live in another key; the
parser therefore still distinguishes the shapes and `inspect` names the key
that carries the objects.

## RPC body keys (verified against a live instance)

Penpot answers a `params-validation` error naming the parameters a body is
missing, so the probe modes pin the key set without guessing:

| RPC | keys (from Penpot's own validation) |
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

The API answers **Transit** (`application/transit+json`) unless the client asks
for `Accept: application/json`; the transport sends that header, so every body
the adapter parses is plain JSON.

Probe modes of `penpotter-spike`:

```bash
# which path prefix the deployment serves (read-only)
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike probe
# empty bodies: Penpot names the required parameters of every RPC (read-only)
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike probe-rpcs
# the adapter's candidate bodies with random UUIDs: is the key set accepted?
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike probe-shapes
```

`probe-shapes` sends identifiers that do not exist, so no call can find or
modify anything; a line marked `BODY-SHAPE MISMATCH` means the adapter's key set
still differs from what the instance validates. Every RPC body the adapter
builds passed that validation on design.penpot.app (2026-12-28).

`probe-shapes <file-id>` additionally sends candidate `add-obj` changes to
`update-file` for that file and prints Penpot's answer to each. **Point it at a
scratch file only:** an accepted candidate bumps the file's revision (see the
`add-obj` section below).

## File history (saved versions)

Penpot keeps *snapshots* of a file (the History tab). `penpotter-spike
probe-history` sends empty bodies to candidate history RPC names; on
design.penpot.app these exist:

| RPC | keys (from Penpot's own validation) |
|---|---|
| `get-file-snapshots` | `file-id` (read-only list) |
| `get-file-snapshot` | `file-id`, `id` (read-only preview of one version) |
| `update-file-snapshot` | `file-id`, … |
| `create-file-snapshot` | `file-id`, … |
| `delete-file-snapshot` | `file-id`, … |
| `lock-file-snapshot` | `file-id`, … |
| `unlock-file-snapshot` | `file-id`, … |
| `restore-file-snapshot` | `file-id`, `id` |

`restore-file-version`, `restore-file` and `get-file-versions` do not exist.
A snapshot list answer carries `id`, `revn`, `label` (`internal/snapshot/<revn>`
for the automatic versions), `createdAt`, `createdBy` and `deletedAt`.
`restore-file-snapshot` answers HTTP 204 without a body, starts a new revision
and sets a fresh `vern`, so the restored content is read back with `get-file`.

```bash
# which file-history RPC names exist (empty bodies, validation only)
./target/debug/penpotter-spike probe-history
# the saved versions of a file (read-only)
./target/debug/penpotter-spike snapshots <file-id>
# one saved version, summarized like the file read (read-only)
./target/debug/penpotter-spike snapshot <file-id> <snapshot-id>
# what restore-file-snapshot needs besides the file id (validation only)
./target/debug/penpotter-spike snapshot-params <file-id>
# restore a saved version and read the file back
./target/debug/penpotter-spike restore-snapshot <file-id> <snapshot-id>
```

Restoring is a write: it adds a revision to the file's history, so point it at
a file whose history you really want to change.

The semantic shape tools run through the same entry point:

```bash
# read-only: the penpot_list_shapes / penpot_get_shape projections
./target/debug/penpotter-spike list-shapes <file-id>
./target/debug/penpotter-spike get-shape <file-id> <shape-id>
# writes (scratch file only): create a rect, rename a shape, read back
./target/debug/penpotter-spike add-rect <file-id> <name> <x> <y> <width> <height>
./target/debug/penpotter-spike rename-shape <file-id> <shape-id> <name>
# geometry through the tool layer (scratch file only): one Transit mod-obj
./target/debug/penpotter-spike set-geometry <file-id> <shape-id> x=60
# diagnostics: the stored object of one shape; one mod-obj with one set per argument
./target/debug/penpotter-spike raw-shape <file-id> <shape-id>
./target/debug/penpotter-spike set-attr <file-id> <shape-id> x=60 "selrect={\"x\":60}"
```

`set-attr` is how F-P6-1 was bisected: `x=60` alone answers HTTP 200 and leaves
the stored `selrect`/`points` at the old values, while a JSON `selrect` or
`points` value is rejected. It is a diagnostic, not a tool — it sends whatever
it is given.

Transit diagnostics: `transit-tags <file-id>` reads the file with
`Accept: application/transit+json` and lists the tags Penpot's Transit writer
emits (`rect`, `point`, `shape`, `matrix`, …); the deployment's Transit reader
understands the same short names. `transit-probe <file-id> <shape-id>
<rect-tag> <point-tag>` sends one geometry change with those tags and prints
the verbatim answer — with `rect` and `point` it answers HTTP 200 and the
read-back shows the new box, `selrect` and `points`.

A `get-file` answer carries the pages either as `data.pages-index` (object keyed
by page id) or as `data.pages` (array of page objects); `objects` may be a map
or an array. Both shapes are parsed; an unexpected answer prints a typed key
inventory (`top-level:` / `data:` / `data.pages[0]:`) instead of failing blind.

## Change protocol (design edits without a browser)

The REST API edits files through *changes* (event sourcing): `get-file` returns
the file with its `revn`/`vern`, and `update-file` applies a vector of changes
against exactly that revision. `crates/penpotter-adapter-penpot/src/files.rs`
holds the mapping half of that protocol (`parse_revision`, `pages`,
`select_shape`, `mod_obj_set`, `update_file_body`, `new_session_id`); the spike
runner `penpotter-spike` uses it to prove the round trip end to end.

```bash
# read-only: print revision, pages and the shape a change would address
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike read <file-id>

# write: rename one shape via one `mod-obj` change and verify by reading back
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike rename <file-id> "Spike Rectangle"
```

The run is deliberately conservative: exactly one attribute (`name`) of one
shape, idempotent (`set`, never increment) and minimal in scope, and the effect
is verified by a second `get-file`. `update-file` needs a `session-id` (UUID v4
minted per run) and the `revn`/`vern` read immediately before, so a concurrent
edit makes Penpot reject the change instead of silently overwriting it.

The same binary is the place to check the remaining unknowns against a real
instance: whether Penpot accepts the `mod-obj`/`set` shape as sent, and whether
`add-obj` (new shapes) and `duplicate-file` need further parameters.

### Live findings (2026-12-28, design.penpot.app)

- **Path prefix:** `/api/rpc/command/<rpc>` answers; `/api/main/<rpc>` returns
  HTTP 404 (`null`). The adapter defaults to `/api/rpc/command/`.
- **Content negotiation:** the API supports `application/json` and
  `application/transit+json`; **transit is the default**. The transport now
  sends `Accept: application/json`, otherwise Penpot answers Transit-encoded
  bodies (`["^ ","~:type",...]`) that this adapter does not decode.
- **Parameter names are RPC-specific, and all settled live:** `get-file`,
  `rename-file`, `delete-file`, `duplicate-file` and `delete-project` take `id`,
  `get-project-files` and `rename-project` take `project-id`, `create-file`
  takes `project-id` + `name`, `get-projects`/`search-files`/`create-project`
  take `team-id`. `penpotter-spike probe-rpcs` sends an empty body to every RPC
  and prints Penpot's `params-validation` message, which names the required
  parameters; `probe-shapes` then confirms the adapter's own key sets.

```bash
PENPOTTER_PENPOT_TOKEN=<token> ./target/debug/penpotter-spike probe-rpcs
```

### `add-obj` (new shapes) — what the live instance validated

- `update-file` validates `changes` before it touches the file, so an
  incomplete change answers `params-validation` and names the offending key:
  - a minimal `obj` (no geometry) → `invalid params for update-file (obj)`,
    `:in [:changes 0 :obj :x]`, schema `:app.common.schema/number`, so `x`, `y`,
    `width` and `height` are required;
  - with `x`/`y`/`width`/`height` only → `:in [:changes 0 :obj :selrect]`,
    schema `:map {:title "RectAttrs"} [:x …]`, so `selrect` is required too.
- A complete candidate is accepted (HTTP 200):
  `{"type":"add-obj","id":<shape>,"page-id":<page>,"frame-id":<frame>,"obj":{…}}`
  where `obj` carries `id`, `type`, `name`, `frame-id`, `parent-id`, `x`, `y`,
  `width`, `height`, `rotation`, `selrect` (`x`,`y`,`width`,`height`,`x1`,`y1`,
  `x2`,`y2`), `points` (the four corner points), `transform` and
  `transform-inverse` (`a`,`b`,`c`,`d`,`e`,`f`).
- `get-file` answers shapes in **camelCase** (`frameId`, `parentId`, `pageId`,
  `transformInverse`, `constraintsH`/`constraintsV`); the request decoder
  accepts both spellings, so the kebab-case change body is safe.
- **A page id that does not exist is no safety net.** Penpot answered HTTP 200
  to the complete candidate and bumped the file's revision, without leaving a


### `add-obj` proven end to end (2026-12-28, scratch file)

`penpotter-spike create-rect <file-id>` runs the whole round trip on the first
page of a file: `add-obj` a 120×80 rectangle into the page's root frame (the
nil UUID), read the file back (shape present, geometry equal, the root frame
lists the new id), remove it with `del-obj` and read the file back again (shape
gone). Every accepted change bumps the revision, so point it at a scratch file.

Observed on the scratch copy `e7772416-…`:

```text
add-obj on file e7772416-… revn=68 vern=0 page=bbaec273-… frame=00000000-… obj=504d1d14-…
update-file -> no revision in the answer
read-back: revn=69 shape present: id=504d1d14-… type=rect name="penpotter rect" x=0 y=0 width=120 height=80 (geometry matches)
parent frame lists the new shape: true
del-obj -> no revision in the answer
read-back: revn=70 shape present: no
VERDICT: add-obj created the rectangle with the sent geometry, del-obj removed it
```

The camelCase object map the adapter sends (`files::rect_object`) is stored and
answered back unchanged; `del-obj` carries `type`, `id` and `page-id`.

`penpotter-spike list-shapes <file-id>` and `get-shape <file-id> <shape-id>` run
the read-only semantic tools (`penpot_list_shapes`, `penpot_get_shape`) through
the same adapter entry point the MCP server uses — the smoke test that they
answer compact projections on a real file (2097 shapes → 50 returned with the
page list, one shape's placement and box) instead of the raw `get-file` answer.

