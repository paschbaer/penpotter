# Project Brief

## Project

- **Name:** penpotter
- **Repository:** D:/repos/penpotter
- **Status:** P1 scaffold complete (protocol layer, stub tool)
- **Last reviewed:** 2026-12-28

## Purpose

penpotter is an MCP server for the Penpot REST API (v2.17). It gives coding
agents a stable tool surface for Penpot projects and files (token auth,
`get-projects`, `get-file`, `get-project-files`, `search-files`).

## Target Users

- Coding agents (via MCP) that read and manage Penpot design assets.
- Maintainers who run the server locally (stdio or HTTP).

## Goals

1. Port the proven MCP transport layer (stdio, streamable HTTP, legacy SSE).
2. Keep the server crate free of domain logic (ports + composition root).
3. Add the Penpot REST adapter and domain tools in P2.

## Non-Goals (P1)

- Penpot REST calls, token handling and domain tools (P2).
- Plugin-API / shape-level editing (option C2 was not chosen).

## Success Criteria

- `cargo build`, `cargo test`, `cargo clippy -D warnings` green through
  `tools/cargo-low.cmd`.
- No guidance references remain in the source tree.
- `tools/list` returns the frozen catalog (stub tool `penpotter_info`).
