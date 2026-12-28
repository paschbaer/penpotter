# Active Context

This file describes the current working state. Keep it concise and update it after substantial work.

## Current Focus

P0 (repository baseline) is done. Implementation of the penpotter MCP server starts on
`feature/001-penpotter-scaffold` (branched from `develop`, which branches from `main`).

## Current State

- `main`: baseline commit (cleaned workspace, `penpotter-mcp-server` skeleton,
  `tools/cargo-low.cmd`, `.gitignore`).
- `develop`: integration branch, currently identical to `main`.
- `feature/001-penpotter-scaffold`: active implementation branch.
- `crates/penpotter-mcp-server`: empty skeleton (lib + placeholder binary), builds cleanly.

## Recent Decisions

- 2026-12-28: Target interface is the Penpot REST API v2.17 (option C1):
  `design.penpot.app/api/main`, token auth via `Authorization: Token <token>`.
- 2026-12-28: Crate split (plan A): `penpotter-mcp-server` (protocol/transports),
  `penpotter-core` (domain, ports), `penpotter-adapter-penpot` (REST client).
- 2026-12-28: Guidance leftovers deleted from the repository; the transport layer of
  the former copy remains available in `D:\repos\Guidance\crates\guidance-mcp-server`
  and is ported module by module on the feature branch.
- 2026-12-28: `.forge/`, `.guidance/state/`, `.guidance/tmp/` and Python bytecode are
  local runtime state and gitignored.

## Open Questions

- Do the Guidance workflow assets (`.guidance/`, `.agents/skills/`, `.claude/`, `.github/`)
  stay in the repository? AGENTS.md references them; deletion was not decided.
- AGENTS.md references `.github/prompts/code-review-checklist.prompt.md` and
  `.github/prompts/fill-memory-bank.prompt.md`, but `.github/prompts/` is empty.

## Next Actions

1. P1: port the transport-neutral modules (`wire`, `stdio`, `http`, `sse`,
   `progress_stream`, `startup`) and replace the `guidance_api` boundary with own ports.
2. P2: `penpotter-core` domain models and ports, `penpotter-adapter-penpot` for the
   Penpot REST API.
3. P3: tool catalog, schemas, tests.
4. P4: README, remaining memory-bank documents.

## Last Updated

2026-12-28
