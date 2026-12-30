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

### Penpot's stored geometry is record-typed, so a JSON `mod-obj set` cannot write it

- **Date:** 2026-12-28
- **Context:** Building a geometry (move/resize) tool on the JSON change protocol.
- **Observation:** `mod-obj` with `set x` answers HTTP 200 (revn 75) and leaves
  `selrect`/`points` at the old values. Adding `set selrect` / `set points`
  answers HTTP 500, code `assertion`, "invalid shape found '<id>'"; the malli
  explain names `[:selrect]` with `[:fn app.common.geom.rect/rect?]` and
  `[:points 0]` with `:app.common.geom.point/point`. `skip-validate: true` in
  the `update-file` body does not skip this check.
- **Root cause:** Penpot types the stored geometry as `Rect`/`Point` records
  and `rect?` is `(instance? Rect o)` (`app.common.geom.rect`). The shape
  schema decodes JSON maps into records on read and for `add-obj` objects, but
  the `set` operation's `val` is `:any` — it reaches the shape as a plain map.
  The frontend sends records over transit, which plain JSON cannot express.
- **Lesson:** the change protocol is JSON-friendly for scalar attributes only.
  Anything the shape schema types as a record (rects, points) needs either
  transit or a path that decodes the whole object (`add-obj`).
- **Action:** geometry stays unwired until the write path is chosen (F-P6-1);
  `geometry.rs` documents the convention and the blocker.
- **Evidence:** F-P6-1 in `memory-bank/remaining-work-plan.md`;
  `crates/penpotter-adapter-penpot/src/geometry.rs`;
  `crates/penpotter-adapter-penpot/src/spike.rs` (`set_attr`).
- **Status:** Validated

### Penpot's Transit record tags are short names — and the server shows them

- **Date:** 2026-12-28
- **Context:** Writing `selrect`/`points` of a shape (F-P6-1); the malli schema
  rejects plain JSON maps because it checks `(instance? Rect o)`.
- **Observation:** a Transit body (`Content-Type: application/transit+json`)
  with `["~#rect", …]` and `["~#point", …]` is accepted — HTTP 200 and the
  read-back shows the new box, `selrect` and the four `points`. Tags such as
  `app.common.geom.rect.Rect` or `app.common.geom.rect/Rect` decode to a
  `TaggedValue` and fail validation. Reading a file with
  `Accept: application/transit+json` lists the tags the server itself writes:
  `rect`, `point`, `shape`, `matrix` (plus `penpot/*` for tokens).
- **Root cause:** Penpot registers its own Transit read/write handlers under
  short tag names; the Clojure record class name is not the tag.
- **Lesson:** for record-typed attributes use a Transit body with the tags the
  deployment's writer emits — keywords as `~:name`, UUIDs as `~u<uuid>`, maps in
  the `["^ ", k, v, …]` array form. Discover the tags with a Transit read
  instead of guessing class names.
- **Action:** `crates/penpotter-adapter-penpot/src/transit.rs` encodes the
  geometry change; `penpotter-spike transit-tags <file-id>` lists the tags.
- **Evidence:** `crates/penpotter-adapter-penpot/tests/transit_geometry.rs`;
  `penpotter-spike set-geometry` on the scratch file (revn 79 → 83,
  `verified: true`).
- **Status:** Validated

### Penpot's validation answer carries a malli `explain` — read it before guessing a payload

- **Date:** 2026-12-30
- **Context:** `penpot_create_ellipse` was refused live with a bare
  `params-validation (invalid params for update-file (obj))`, and the shape had
  to be learned empirically.
- **Observation:** The raw `update-file` error body has a field `explain` whose
  `Errors` list names the failing schema path and, for the shape multi-schema,
  the branch keys — the allowed shape types are `bool, circle, frame, group,
  image, path, rect, svg-raw, text`. `response::penpot_message` keeps only
  `type`, `code` and `hint`, so the tool error dropped the explanation. The
  ellipse shape type is `circle`; an object with `type: ellipse` has no schema
  branch.
- **Root cause:** Penpot's error envelope has four fields and the adapter
  surfaced three; the user-facing tool name (`ellipse`) was assumed to be the
  stored type name.
- **Lesson:** When a Penpot change is refused with `params-validation`, print
  the raw answer (the spike probe does) and read the malli `explain` instead of
  adding candidate payloads by guess. Never assume a Penpot shape type equals
  its UI name — check the schema's branch keys.
- **Action:** F-WT-10 tracks surfacing a bounded `explain` excerpt in the tool
  error; the ellipse type is fixed in `objects.rs`/`shape_types.rs` and the
  live re-run verified `type: circle`.
- **Evidence:** memory-bank/activeContext.md "Live verification of the write
  tools (design.penpot.app, 2026-12-30)"; `penpotter-spike probe-shapes`.
- **Status:** Validated

### Penpot validates id-valued change attributes as UUIDs — reparenting needs a Transit body

- **Date:** 2026-12-30
- **Context:** Implementing reparenting (`penpot_move_shape`) and group creation against the live deployment.
- **Observation:** A JSON `mod-obj set` of `parentId`/`frameId` strings is refused with `assertion (invalid shape found …)` (`:app.common.schema/uuid`); the accepted `mov-objects` change (schema `parent-id` + `shapes`) returned HTTP 200 but changed neither `parentId` nor the parents' `shapes` lists. `add-obj` objects with string ids work (the shape decoder converts them), and `add-obj` registers the new object in its parent's `shapes` list.
- **Root cause:** Penpot's JSON decoder converts ids inside a shape object (`decode_shape`) but not inside a change attribute value; `mov-objects` is a reorder change for shapes already in the container, not a reparent.
- **Lesson:** Write reparenting as a Transit `mod-obj` change set with `~u` codes (`~:parent-id`, `~:frame-id`, `~:shapes` as an array of `~u`), plus both parents' `shapes` lists. When validation refuses a payload, the bounded `explain` excerpt in the tool error names the failing schema path.
- **Action:** `structure::reparent_changes`, `transit::mod_obj_set_transit`; tests in `tests/structure_attrs.rs` and `tests/shape_type_tools.rs`.
- **Evidence:** live run 2026-12-30: `penpot_move_shape` revn 163 → 164, `penpot_create_group` revn 164 → 166, both `verified: true`.
- **Status:** Validated

## Avoid These Mistakes

- **Sending `update-file` to a design file "because the ids are random".** It
  bumps `revn` and pollutes that file's history. Use a scratch file.
- **Trusting the Penpot sources over the served schema.** The live instance
  named `:obj :x`/`:y`/`:width`/`:height` and then `:obj :selrect` as required
  keys of an `add-obj` object.
- **Assuming a JSON `mod-obj set` can write any shape attribute.** Scalar
  attributes are fine; `selrect` and `points` are records (`rect?`/`point?`),
  so a JSON `set` on them is rejected — send a Transit body with the short
  record tags (`rect`, `point`) instead.
- **Assuming a Penpot shape type equals its UI name.** The ellipse type is
  `circle` (the shape schema has no `ellipse` branch); read the malli `explain`
  of a refused change — the raw error body lists the allowed types.
- **Comparing a written fill/stroke map with the read-back verbatim.** Penpot
  stores those maps in camelCase and accepts kebab-case aliases, so the
  read-back must be compared in the stored form (`properties::stored_form`) or
  a successful write reports `verified: false`.

- **Adding a cloned subtree directly with nested `parentId`s.** Penpot validates the file's referential integrity after every change: add the copies flat into the target frame first, then rebuild the nesting in a second Transit change set. Likewise an image fill's `fill-image` `width`/`height` are integers — a float is refused by the schema.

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
