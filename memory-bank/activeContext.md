# Active Context

## Current Focus

`feature/002-penpotter-change-protocol` prepares the spike that proves design
edits through the Penpot REST change protocol (`get-file` → `update-file`),
i.e. without a browser, a plugin or the Penpot MCP bridge.

## Current State

- `develop` holds the merged P1/P2 work (`b368b69`).
- `crates/penpotter-adapter-penpot/src/files.rs`: file model subset
  (`FileRevision`, `pages`, `select_shape`, `find_shape`) and the change
  builders (`mod_obj_set`, `update_file_body`, `new_session_id`).
- `crates/penpotter-adapter-penpot/src/spike.rs`: the read → change → read-back
  flow with a verdict line.
- `penpotter-spike` binary: `--file <file-id>` (read-only) and
  `--rename "<name>"` (one `mod-obj` set change plus verification).
- `penpotter-core`: new `ErrorCode::UpstreamProtocol` (`upstream.protocol`) for
  an unreadable file answer.
- Live probe against design.penpot.app confirmed: `/api/rpc/command/` answers
  (200), `/api/main/` is 404; responses default to **transit+json**, so the
  transport now sends `Accept: application/json`; `get-file` requires `id`
  (not `file-id`) — the adapter sends `id` for `get-file` and `rename-file`.
- `penpotter-spike --probe-rpcs` is prepared (not yet run): it sends an empty
  body per RPC and prints Penpot's validation message, which names the required
  parameters — the way to settle `duplicate-file`, `delete-file`,
  `get-project-files`, `rename-project`, `delete-project`.
- Tests: 168 green, `clippy -D warnings` clean; `tests/change_protocol.rs`
  covers the mapping, the session id shape and the spike flow over the fake
  transport.

## Recent Decisions

- 2026-12-28: design edits go through the documented RPC change protocol
  (`update-file`), never through the plugin/browser bridge.
- 2026-12-28: the spike touches one attribute of one shape and verifies by
  reading the file again — no speculative `add-obj` until the write path is
  proven.

## Recent Decisions

- 2026-12-28: the RPC path prefix defaults to `/api/rpc/command/` (the route the
  official integration guide uses); `/api/main/` returned HTTP 404 on a real
  instance, so it is only reachable through `PENPOTTER_PENPOT_PATH_PREFIX`.
- 2026-12-28: upstream errors carry the requested URL `(POST <url>)` so a wrong
  prefix or origin is diagnosable from the tool result.

## Findings from the live instance (design.penpot.app)

- `get-teams` answers HTTP 200 with the prefix `/api/rpc/command/` — the prefix
  default is confirmed; `/api/main/` is 404 there.
- `Accept: application/json` is mandatory, otherwise Penpot answers in Transit.
- `--probe-shapes`: all candidate bodies pass Penpot's validation except the
  three that the probe itself mis-filled (get-projects, rename-file,
  rename-project — probe arguments fixed later); every call ends in
  `object-not-found`, so no mutation happened.
- `data.pages` is an array of page **ids** (strings); the page objects live in
  another key. `--inspect --file <id>` prints the structure inventory.

## Live findings (Penpot design.penpot.app, 2026-12-28)

- RPC path prefix is `/api/rpc/command/` (`/api/main/` answers 404).
- `Accept: application/json` is required, otherwise Penpot answers in Transit.
- Body keys: `id` for get-file/delete-file/delete-project/rename-*; `file-id`
  for duplicate-file; `project-id` for get-project-files; `team-id` for
  get-projects/search-files/create-project; `name` for create-file/rename-*.
- `get-file` returns `data.pagesIndex` (camelCase) with the page objects and
  `data.pages` as an array of page ids; `revn`/`vern` are top-level.

## Next Actions

1. Run the spike against a real Penpot instance (needs `PENPOTTER_PENPOT_TOKEN`
   and a scratch file); record whether the `mod-obj`/`set` shape is accepted.
2. If accepted: promote the change builders into tools
   (`penpot_update_shape`, later `penpot_create_shape` with `add-obj`) and
   resolve F-P2-1 (`duplicate-file` parameters).
3. `arch-gate` stays `required: false` until a GitNexus index exists.

## Open Questions

- Field names of `rename-file`/`duplicate-file`/`delete-*` still rest on the
  endpoint docs (F-P2-1).

## Spike findings (2026-12-28, live instance)

- The RPC path prefix is `/api/rpc/command/`; `/api/main/` answers 404.
- Penpot answers Transit by default; `Accept: application/json` makes the
  bodies plain JSON.
- Required body keys named by Penpot's validation: `get-file`/`delete-file`/
  `delete-project`/`rename-*` use `id`, `duplicate-file` uses `file-id`,
  `get-project-files` uses `project-id`, `get-projects`/`search-files`/
  `create-project` use `team-id`, `create-file` uses `name` + `project-id`.
- The file answer shape is still unknown: `data.pages-index` is absent, the
  spike now prints a typed key inventory and accepts `data.pages` arrays too.
  Open follow-up F-P3-2.
