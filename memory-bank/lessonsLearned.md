# Lessons Learned

> **Template notice:** This file is a template from `copilot-repo-template`. Replace the placeholders with repository-specific content — see `.github/prompts/fill-memory-bank.prompt.md`.

This document captures reusable, evidence-based knowledge from implementation work, incidents, experiments, reviews, and successful practices.

Do not use it as a chronological activity log. Only record lessons that are likely to influence future decisions or prevent repeated mistakes.

## How to Add a Lesson

For every lesson, include:

- **Date:** When the lesson was validated
- **Context:** What was being attempted
- **Observation:** What happened
- **Root cause:** Why it happened, if known
- **Lesson:** The reusable insight
- **Action:** What should be done differently
- **Evidence:** Relevant issue, pull request, log, test, ADR, or source file
- **Status:** Proposed, validated, or superseded

## Validated Lessons

### A non-existent page id is no safety net for Penpot `update-file`

- **Date:** 2026-12-28
- **Context:** Probing the `add-obj` change schema against a live Penpot file.
- **Observation:** Four candidate changes carrying a random page id were sent to
  `update-file`. The two incomplete ones were rejected by `params-validation`
  (HTTP 400 with the malli path of the missing key). The two complete ones
  answered HTTP 200 with a `lagged` queue entry and bumped the file's revn
  65 → 67; a re-read showed 5 pages and 2213 shapes, no new shape.
- **Root cause:** Penpot validates the change map (malli) before it looks at
  file state, and an `update-file` against a file that another session holds is
  queued and counted as a revision; the unknown page id does not fail the
  request on that path.
- **Lesson:** "random identifiers cannot touch the file" is false for
  `update-file`. Any write probe — even one whose ids cannot exist — belongs on
  a scratch file.
- **Action:** keep the warning in `spike::add_obj_candidates` and in the
  README; obtain a scratch file before write probes.
- **Evidence:** F-P4-1 in `memory-bank/remaining-work-plan.md`;
  `crates/penpotter-adapter-penpot/src/spike.rs` (`add_obj_candidates`).
- **Status:** Validated

### Penpot file history lives under the *snapshot* RPC names

- **Date:** 2026-12-28
- **Context:** Rolling the design file back after the accidental `add-obj`
  probe (F-P4-1).
- **Observation:** `penpotter-spike probe-history` (empty bodies) found
  `get-file-snapshots`, `get-file-snapshot`, the `update-`/`create-`/`delete-`/
  `lock-`/`unlock-file-snapshot` family and `restore-file-snapshot`; the names
  `restore-file-version`, `restore-file` and `get-file-versions` answer 404.
  `restore-file-snapshot` needs exactly `{file-id, id}`, answers HTTP 204 and
  bumps revn (68 → 69) with a fresh `vern`. The snapshot list labels the
  automatic versions `internal/snapshot/<revn>` (`createdBy: system`).
- **Root cause:** The UI calls them versions; the RPCs call them snapshots.
- **Lesson:** RPC names do not follow the UI wording. An empty-body probe of
  candidate names settles them without guessing and without touching a file.
- **Action:** `history.rs` (`probe_history_rpcs`, `list_snapshots`,
  `inspect_snapshot`, `restore_snapshot`); the spike subcommands
  `probe-history`/`snapshots`/`snapshot`/`snapshot-params`/`restore-snapshot`.
- **Evidence:** F-P4-1 in `memory-bank/remaining-work-plan.md`;
  `crates/penpotter-adapter-penpot/src/history.rs`;
  `crates/penpotter-adapter-penpot/tests/history_protocol.rs`.
- **Status:** Validated

## Avoid These Mistakes
## Avoid These Mistakes

- **Sending `update-file` to a design file "because the ids are random".** It
  bumps `revn` and pollutes that file's history. Use a scratch file.
- **Trusting the Penpot sources over the served schema.** The live instance
  named `:obj :x`/`:y`/`:width`/`:height` and then `:obj :selrect` as required
  keys of an `add-obj` object.

## Proposed Lessons

No proposed lessons yet.

## Superseded Lessons

No superseded lessons yet.

## Entry Template

Copy this section when adding a lesson:

```markdown
### Short Descriptive Title

- **Date:** YYYY-MM-DD
- **Context:** TODO
- **Observation:** TODO
- **Root cause:** TODO
- **Lesson:** TODO
- **Action:** TODO
- **Evidence:** TODO
- **Status:** Proposed | Validated | Superseded
```
