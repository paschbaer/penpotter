# Technical Context

## Stack

- Rust 1.99.1 (edition 2021), workspace lints `unsafe_code = forbid`,
  `clippy::all = warn`.
- tokio (rt-multi-thread, macros, time, sync, signal), axum 0.8 (http1, json,
  tokio), tokio-stream, serde_json (preserve_order), sha2, getrandom.
- Dev: tower (util), http-body-util, tempfile.

## Layout

```text
crates/penpotter-core/         ports, catalog, error contract
crates/penpotter-mcp-server/   protocol layer + transports + tests
test-fixtures/tool-catalog.json  frozen tool catalog
.agents/skills/plain-workflow-orchestration/  guidance workflow skill
.guidance/                     guidance workflow configuration
```

## Commands

```bash
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd build --workspace
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd test --workspace --no-fail-fast
CARGO_PROFILE_DEV_DEBUG=0 ./tools/cargo-low.cmd clippy --workspace --all-targets -- -D warnings
```

## Configuration

- Env contract: `PENPOTTER_BIND_HOST`, `PENPOTTER_WORKSPACE_ROOT`,
  `PENPOTTER_AUTH_TOKEN`, `PENPOTTER_TRANSPORT`, `PENPOTTER_SSE_*`, `PORT`,
  `KEEP_ALIVE_TIMEOUT_MS` (see README).
- Pinned startup report fixture:\n  `crates/penpotter-mcp-server/tests/compat/startup-report.json`.
- Secrets: never committed; the bearer token comes from the environment.
