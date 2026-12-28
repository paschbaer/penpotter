---
name: guidance-plain-workflow
description: Starts a Guidance MCP workflow in the default plain plan-driven mode (standard-development) and drives it via plan-level submissions. Use when the user asks to "start a workflow" for a normal change with NO Spec-Kit feature folder involved. Do not use when specs/<id>/tasks.md artifacts exist or the user mentions spec-kit.
---

# Guidance Workflow — Plain Plan-Driven Mode (Mode 1)

## When to use
The user wants a guided development workflow for a task, and there is no
Spec-Kit feature (no `specs/<id>/` with spec.md/plan.md/tasks.md) to import.

## Workspace resolution

- `start_workflow` takes the workspace's REGISTERED NAME (kebab-case, e.g. `dcfamily`) — never a display name, a host path, or free text from the request.
- Discover the registered name BEFORE calling: check prior run records, the repository's `.guidance/` configuration, or ask the operator. Do not guess.
- If the workspace is not yet registered: register it with
  `registry_register { name: "<kebab-case>", root: "<absolute repository path>" }`
  — Windows paths are supported (e.g. `D:\repos\cabp`); there is no
  Docker/pool path indirection. On failure, ask the operator; do not guess.

## Worktree work

Applies whenever the task is implemented on a feature branch in a linked git
worktree rather than in the main checkout.

1. **Create and verify the worktree first.** `git worktree add <path> -b
   feature/<name> <base>`. Never trust the command's exit code alone — confirm
   with `git worktree list` and `git -C <path> rev-parse --abbrev-ref HEAD`
   that the path exists and carries the feature branch.
2. **Prefer a worktree inside the project root** (`<repo>/.worktrees/<name>`,
   gitignored here). A worktree outside the project root is unreachable for
   the host file tools (FR-021 confinement) — in that case open the editing
   session in the worktree itself.
3. **Register the WORKTREE path, never the main checkout**, under a derived
   temporary name that is not the repository name:
   `registry_register { name: "<repo>-<worktree-name>", root: "<absolute worktree path>" }`.
   If the call fails with `root does not exist` for OTHER entries, remove the
   orphaned worktree entries first (the registry validates the whole list,
   fail-closed) and retry.
4. **Always start with `workspace`.** Without it the session silently binds to
   the guidance boot workspace. Do not combine `workspace` with a
   `workspaceRootHint` that points at a different root.
5. **Verify the binding before the first submission.** The `start_workflow`
   response must report `workspaceRoot` equal to the worktree path. On a
   mismatch: `cancel_workflow`, fix the registration, start again — never
   continue in a session bound to the wrong root.
6. **Scope graph evidence per worktree.** The GitNexus index is per path; when
   the plan relies on it, re-index the worktree path first.
7. **Deregister last.** After the merge, remove the temporary entry with
   `registry_register { name, root, remove: true }` and report it to the
   operator.

### Multi-root sessions — one workflow per repository

A Forge session may hold several folders in one editor window, but a guidance
workflow binds to exactly ONE workspace root: it anchors `.guidance/state`, the
evidence paths, git HEAD and the phase gates. Multi-root widens what the AGENT can
reach; it does not give the workflow a second identity.

- The workflow's workspace MUST be the repository that owns the feature, and that
  repository SHOULD be the session's PRIMARY folder. Relative paths in the
  artifacts resolve against the primary folder, and the gate operations
  (lint/build/test from `.guidance/operations.json`) run there only.
- Start by registered name (`forge`, `guidance`, ...), never by relying on the
  process boot root: in a multi-root window the boot root is arbitrary.
- If the feature's repository is only a SECONDARY folder of the window, do not
  start a workflow against it. Either open that repository as the primary folder,
  or finish the current repository's workflow first and hand over.
- A repository without `.guidance/` cannot own a workflow: run the configuration
  assistant in it, then `registry_register` it.
- Cross-repository work is two workflows, not one: repository A's workflow ends
  (converge + complete) before repository B's starts. What crosses is a written
  handover — the receiving workspace name, the source session id and spec id, and
  the concrete open tasks — written where the receiving workflow reads it
  (`memory-bank/remaining-work-plan.md` or the receiving spec folder).

## Procedure
1. Start the session WITHOUT `workflowId` (this selects the default
   `standard-development` workflow):
   `start_workflow { workspace: "<registered-name>", request: "<task>" }`
   The workspace must be the registered NAME, never a host path.
2. Drive the phases with plan-level submissions only:
   - `understand` → `submit_understanding` (summary, assumptions, acceptance criteria)
   - `plan` → `submit_plan` (stable task IDs, dependencies, affected files)
   - `implement` → `submit_implementation` (implementedTasks, changedFiles)
   - review loops via `submit_implementation_review` on findings
   - `verify` → `submit_verification`
   - `complete` → `complete_workflow` (runs completion operations/gates)
3. After EVERY transition, read guidance with `get_current_guidance`.

## Hard rules
- Do NOT call `import_spec_kit_artifacts` or any task tool — that switches
  behavior to mode 2 semantics and is not this mode.
- Never set a `workflowId` — plain mode is the default.
- Respect phase gates (lint/test/build `beforeExit` operations); a red gate
  is a finding, not a bypass.
