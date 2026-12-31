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

### `mov-objects` reparents only in its Transit form (a JSON change has no effect)

- **Date:** 2026-12-31 (supersedes the 2026-12-30 conclusion that `mov-objects` cannot reparent)
- **Context:** `penpot_move_shape` / `penpot_create_group` against the live deployment.
- **Observation:** The live malli schema names the `mov-objects` change as
  `{:type :mov-objects, :page-id uuid?, :parent-id uuid (required), :shapes any
  (required), :index int?, :after-shape any?, ...}`. Sent as JSON (uuids as
  strings) it answers HTTP 200 with a `lagged` entry and changes nothing. Sent
  as a **Transit** change (`~:mov-objects`, `~:parent-id` and `~:shapes` as
  `~u` codes, optional `~:index`) it reparents: the shape's `parentId` and
  `frameId` follow the new parent, the old parent's `shapes` list loses the
  ids, the new parent's list gains them in `shapes` order (at `index` when
  given) — one change can move several shapes, also into a group.
- **Root cause:** the change's `:shapes` is a collection of UUIDs and
  `:parent-id` a UUID; a JSON body carries strings, which the schema's
  permissive `:any` on the change map does not coerce, so nothing matches and
  the change is accepted as a no-op.
- **Lesson:** a change whose values are all UUIDs/keywords (no records needed)
  can still require a Transit body. "HTTP 200 with a lagged entry" is not proof
  of an effect — always read the file back.
- **Action:** `transit::mov_objects_change`; `structure::move_shape` and
  `shape_types::create_group` use it; tests in `tests/structure_attrs.rs`,
  `tests/shape_type_tools.rs`, `tests/encoding.rs`.
- **Evidence:** live run 2026-12-31: move revn 185 → 187, group revn 187 → 189,
  all `verified: true`; `tests/encoding.rs::mov_objects_change_encodes_keywords_uuids_and_the_index`.
- **Status:** Validated

### `add-obj` stores its change `parent-id`/`frame-id` and registers in that parent's list — a subtree clone fits in ONE call

- **Date:** 2026-12-31
- **Context:** `penpot_duplicate_shape` needed two `update-file` calls (flat adds,
  then a Transit nesting fix-up) because a single call with nested `parentId`s
  was rejected with `referential-integrity`.
- **Observation:** Penpot's `add-obj` overwrites the object map's `parentId`
  with the change's own `parent-id` (defaulting to `frame-id`) and appends the
  new id to that parent's `shapes` list; a parent added earlier in the same
  change vector is already there. Emitting the copies parents-first with their
  final `parent-id`/`frame-id` and their mapped `shapes` list therefore
  produces a consistent tree in one call — proven live on a frame, on a group
  of two rects and on a leaf inside a group (`updateCalls: 1`).
- **Root cause:** the earlier failure was not a per-change referential check: the
  `add-obj` changes inherited the wrong parent because the change's `frame-id`
  won over the object map's nested `parentId`.
- **Lesson:** when a Penpot change carries both an object map and change-level
  reference fields, the change fields win. Test the exact nesting against the
  live instance before adding a second round trip.
- **Action:** `changes::add_obj_in_parent`; `structure::duplicate_shape` single
  call; `shape_types::create_group` adds the group with `parent-id` too.
- **Evidence:** live 2026-12-31 (revn 189 → 190, 3 copies, `verified: true`;
  leaf in a group revn 190 → 191); `tests/structure_attrs.rs`.
- **Status:** Validated

### A rotation about the shape centre is stored as a *relative* matrix plus the shape's own box

- **Date:** 2026-12-31
- **Context:** `penpot_set_shape_rotation` wrote `transform` as the
  centre-translating matrix `T(c)·R·T(-c)` (e, f ≠ 0) and `selrect` as the
  bounding box of the rotated corners.
- **Observation:** Penpot's own pipeline
  (`app.common.geom.shapes.transforms`: `apply-transform` → `calculate-selrect`
  → `calculate-transform`, and `transform-matrix`) stores a rotation about the
  box centre as: `transform` = the pure rotation matrix (`a=cos, b=sin,
  c=-sin, d=cos`, `e = f = 0`) and its inverse; `points` = the rotated corners
  about the centre; `selrect` = the shape's own box (unrotated width/height
  around the same centre, so `x`/`y`/`width`/`height` stay); `rotation` = the
  angle modulo 360. The renderer builds `translate(centre) · transform ·
  translate(-centre)`, so a stored `transform` that already carries the centre
  translation is applied twice and displaces the shape.
- **Root cause:** the matrix convention was derived from SVG layout alone and
  the bounding box was assumed to be `selrect`; Penpot keeps the unrotated box
  as `selrect` and puts the rotation into the relative matrix only.
- **Lesson:** for any shape geometry Penpot's frontend "recomputes", read the
  common transform code (`apply-transform*`, `calculate-transform`) before
  writing the derived attributes by hand; `transform` is relative to the shape
  centre, not absolute.
- **Action:** `geometry::rotation_matrix(degrees)`, `rotated_points`,
  `normalized_rotation`, `rotation_matches`; `tests/rotation_tool.rs`.
- **Evidence:** live 2026-12-31: 45° on a 120×80 rect (revn 191 → 192,
  `verified: true`), raw shape shows `transform = {a: cos, b: sin, c: -sin,
  d: cos, e: 0, f: 0}`, `selrect` unchanged, corners rotated about (100, 90);
  `penpot_set_shape_geometry` still refuses the rotated shape.
- **Status:** Validated

### Keyword-typed fill/stroke values are the closed malli schema sets — read them from the `explain`

- **Date:** 2026-12-31
- **Context:** The Transit fills/strokes encoder converted a fixed allowlist
  (`stroke-alignment`, `stroke-style`, `stroke-caps`).
- **Observation:** Sending an unknown key or a wrong enum value makes Penpot's
  500 `assertion` answer print the whole `StrokeAttrs`/`FillAttrs` map schema:
  the maps are `:closed true`, and the keyword-typed fields are
  `stroke-alignment` (`center|inner|outer`), `stroke-style`
  (`solid|mixed|dashed|dotted`), `stroke-cap-start`/`stroke-cap-end` (arrow and
  marker names plus `nil`), and the nested `type` of `fill-color-gradient` /
  `stroke-color-gradient` (`linear|radial`). `stroke-caps` does not exist.
- **Root cause:** the attribute names were guessed from the UI labels instead of
  the served schema.
- **Lesson:** the malli `explain` of a deliberately wrong value is a free,
  authoritative schema dump — use it for closed maps instead of guessing names
  (e.g. `stroke-caps` vs `stroke-cap-start`/`stroke-cap-end`).
- **Action:** `transit::KEYWORD_ATTRS` / `GRADIENT_TYPES` /
  `validate_keyword_values`; invalid values fail locally with
  `contract.invalid_arguments`; `tests/property_tools.rs`, `tests/encoding.rs`.
- **Evidence:** live 2026-12-31 (stroke enums revn 192 → 193, gradient fill
  revn 193 → 194, `verified: true`; invalid `stroke-style: wavy` refused
  locally).
- **Status:** Validated

### Penpot's `valid-move?` gate silently skips moves that cross a component boundary

- **Date:** 2026-12-31
- **Context:** `penpot_move_shape` and `penpot_create_group` on shapes of a component; the component (main instance, copy, child) was built in the scratch file through the change protocol: `add-component` ({id, name, path, main-instance-id, main-instance-page}), `mod-obj` sets of `component-root` / `component-id` / `component-file` / `main-instance` on the main frame, then one `add-obj` for the copy root (with `shape-ref`, `component-id`, `component-file`, `component-root`) and one for its child (with `shape-ref` only).
- **Observation:** a frame inside a frame, an instance root moved between plain frames, a plain shape moved into a component main, the main moved into a frame and a cloned instance all answered `verified: true`. A move into a copy, out of a copy, and a copy under its own main answered HTTP 200 with a `lagged` entry and changed nothing (`verified: false`). Cloning a component main answered HTTP 400 `referential-integrity` with a hint and no detail.
- **Root cause:** `app.common.files.changes/valid-move?` refuses (returns false and `mov-objects` leaves the objects untouched) when the moved shape's parent or the target parent carries `shape-ref` (a component copy) — unless `allow-altering-copies` is set — and when the moved subtree and the target's ancestor chain share a `component-id` (`cfh/components-nesting-loop?`). The frontend's `relocate-shapes` never sets `allow-altering-copies` either, so the UI cannot make those moves. A cloned main keeps `mainInstance` and the same `component-id`, so its copy fails `check-component-main-head` (`invalid-main-instance-id`); Penpot's UI creates a new component (`add-component`) from the copy instead.
- **Lesson:** the component model in the file answer: a copy = every shape carries `shapeRef`, the copy root also `componentId` + `componentFile` + `componentRoot` (`true`); a main = another shape with `mainInstance` + `componentId` + `componentFile` + `componentRoot` and no `shapeRef`. A cloned subtree keeps the component link per shape: a copied shape keeps it when it is an instance head (`componentId`) or sits under one inside the copied subtree (Penpot's `duplicating-component?`); every other copied shape is detached (`detach-shape`: drop `componentId`, `componentFile`, `componentRoot`, `mainInstance`, `remoteSynced`, `shapeRef`, `touched`) — a kept `shapeRef` would make two children of the copy refer to the same main shape (`duplicate-ref`). A subtree that contains a component main (`mainInstance`) is refused: its copy would be a second main of the same component.
- **Action:** `structure::in_component_copy`, `component_nesting_loop`, `clone_subtree` (linked vs detached); local `contract.invalid_arguments` refusals in `move_shape`, `duplicate_shape` and `create_group` before any write; tests in `tests/move_shape.rs`, `tests/group_verification.rs`, `tests/structure_attrs.rs`, `tests/duplicate_component.rs`.
- **Evidence:** live 2026-12-31, scratch file (revn 195 → 215, snapshot restored to revn 216, 2099 shapes): frame-in-frame 198 → 199, instance move 204 → 205, plain → main 208 → 209, main → frame 209 → 210, instance clone 206 → 207, detached copy of a copy's child 214 → 215 — all `verified: true`; into-copy and out-of-copy moves and the nesting loop `verified: false`; duplicate main HTTP 400 `referential-integrity`.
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

- **Believing HTTP 200 without a read-back.** A JSON-encoded `mov-objects` change (or one naming the wrong `parent-id`) is accepted with a `lagged` entry and changes nothing; every write tool verifies by reading the file back.
- **Setting `parentId` only inside an `add-obj` object map.** The change's own `frame-id`/`parent-id` win (the object's `parentId` is overwritten, and the id is appended to the named parent's `shapes` list) — a subtree clone names `parent-id`/`frame-id` per copy, parents first, in one call. Likewise an image fill's `fill-image` `width`/`height` are integers — a float is refused by the schema.

- **A `mov-objects` on a shape inside a component copy, or into one, or a copy of a component under its own main.** Penpot's `valid-move?` skips the move silently (HTTP 200, `lagged`, no change — the read-back reads `verified: false`); refuse locally instead of sending it.
- **Cloning a component main verbatim, or keeping `shapeRef` on a copy of a shape inside a copy.** The first fails with a bare `referential-integrity` error (Penpot's UI creates a new component instead); the second leaves two children of the copy pointing at the same main shape (`duplicate-ref`).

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
