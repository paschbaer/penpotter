---
name: task-compiler
description: Compile a GitHub Spec Kit tasks.md file containing parallelization metadata into a validated task DAG, execution waves, conflict report, and machine-readable task manifests. Runs a mandatory pre-flight task review (placement, parallel safety, dependency order, exclusive resources) before compiling. Use when planning parallel coding-agent work, validating task dependencies or write scopes, or converting Spec Kit tasks into scheduler input.
---

# Task Compiler

## Purpose

Turn `tasks.md` into deterministic scheduler input. This skill does not implement code and does not start agents.

## Trigger conditions

Use this skill when the user asks to:

- compile or validate Spec Kit tasks;
- derive a task dependency graph or parallel execution waves;
- detect conflicting file ownership or write scopes;
- prepare work packages for multiple coding agents;
- check whether `[P]` task markings are actually safe.

## Required input

A path to a Spec Kit `tasks.md` file. The compiler accepts two metadata
schemes, both documented in `references/task-metadata.md`:

- **Native inline scheme** (default, used by `specs/<id>/tasks.md`): a single
  `- taskmeta:` line per task with `files=[]`, `deps=[]`, `exclusive=[]` and
  `est=NNm`. This is the primary scheme.
- **Fenced `taskmeta` block** (alternate): a fenced ````taskmeta` code block with
  `depends_on`, `write_scope`, `validation`, `agent_profile`, etc.

## Workflow

0. **Pre-flight review — MANDATORY, do not skip, do not compile first.**

   ```bash
   python scripts/preflight_review.py path/to/tasks.md
   ```

   Exit code 0 is required before step 1. On exit 1, fix the reported task IDs and re-run. Never compile a tasks.md whose pre-flight review failed, and never hand the compiler a file whose wave table and metadata disagree — the compiler validates the DAG, but it cannot see a task that was never placed or a same-file dependency that was never declared.

1. Read `tasks.md` and the feature's `plan.md` and `spec.md` when available.
2. Run:

   ```bash
   python scripts/compile_tasks.py path/to/tasks.md --out-dir path/to/generated
   ```

   To let the compiler write the wave table back into `tasks.md` instead of
   pasting it by hand, add `--write-wave-map`. It replaces the region between
   `<!-- task-compiler:wave-map:begin -->` and
   `<!-- task-compiler:wave-map:end -->` with one `| W<n> | ids |` row per
   compiled wave, leaves every byte outside the region untouched (line endings
   included), and exits 1 without writing when the marker pair is missing,
   unbalanced or duplicated. The write is idempotent. `--deterministic` omits
   `generated_at` so two runs over the same input are byte-identical.

   **Wrap the existing table, or delete it.** If the plan already carries a
   hand-authored wave table, put the markers around that table (or remove it).
   Markers placed elsewhere produce two tables, and the pre-flight then reports
   every task as placed more than once — the compiler warns when it detects a
   wave row outside the region. When the plan is invalid, the compiler says so on
   stderr and reports `"wave_map_written": false` instead of writing; a file that
   is not valid UTF-8 exits 3.

   **The emitted rows are the compiled waves.** Once the table is generated, the
   pre-flight's placement and ordering checks become a writer tripwire: they can
   catch a broken writer, not a broken plan. The real gate is the
   declared-metadata comparison (`depends_on`, `write_scope`, exclusive
   resources) against the compiled graph. A hand-authored table remains fully
   supported, and there the checks are a genuine declared-vs-metadata check.

3. Inspect `validation-report.md`. Do not hand invalid output to a scheduler.
4. **Reconcile** — re-run the pre-flight review against the compiled graph:

   ```bash
   python scripts/preflight_review.py path/to/tasks.md --graph path/to/generated/task-graph.json
   ```

   This catches the case where the compiler orders two owners of the same file differently from the declared order, which means a dependency is missing.
5. If both reviews pass, use:
   - `task-graph.json` for machine processing;
   - `execution-waves.md` for human review;
   - `pre-flight-review.md` as the recorded evidence that step 0 was executed;
   - `manifests/*.json` as self-contained work packages.
6. Report concrete errors with task IDs and the smallest correction.

## Metadata fences and wave rows: writer normalises, reader tolerates

A fenced metadata block is accepted when the fence opener is ````taskmeta` or
any single info-string token followed by `taskmeta` (for example
``````yaml taskmeta`). A fence that mentions a taskmeta key but is not accepted
(`depends_on:`, `write_scope:`, `exclusive_resources:`, `estimated_minutes:`,
`agent_profile:`) produces a warning naming its line number, and the task is
*still* diagnosed as missing metadata — a near miss must never pass silently.

The wave table accepts the row prefixes `W`, `EW` and `Wave`; the leading and
trailing pipe stay mandatory, so a prose line that merely starts with `Wave` is
never read as placement. A row may declare an id range (`T010–T013`), which
expands with the same rule the dependency parser uses. The compiler always emits
`W`.

## Pre-flight review (step 0)

`scripts/preflight_review.py` performs the checks that have historically failed *after* compilation: the graph was valid, but the plan behind it was not. It is deliberately independent of the compiler and fails closed.

| Check | Defect it prevents |
|---|---|
| every task placed exactly once in the proposed wave table | a task silently never scheduled (present in the list, absent from the plan) |
| every dependency exists and is strictly earlier | two tasks required by each other in the same parallel step |
| no parallel segment shares or nests a write scope | two agents writing the same file concurrently |
| every file with multiple owners appears in the exclusive-resources table | a serialization point that is only implied by the narrative |
| no directory- or repository-wide write scope | conflicts hidden behind a broad scope instead of declared |
| `[P]` implies a declared write scope | a parallel marker with no evidence for its safety |
| (with `--graph`) compiled order agrees with declared shared-file order | a dependency missing from the metadata |
| a declared path under `tests/` is Cargo-discoverable | a test file Cargo never compiles (the `tests/bdd/foo.rs` trap) |
| a test task does not depend on the implementation of its own module | a test written after its implementation (advisory: inferred by filename stem, suppressible with `acceptance_test: true`) |
| a `--test <name>` named by a validation is provided by the plan or the crate | a validation that can never run |
| a `-p <crate>` resolves to an on-disk or plan-declared `Cargo.toml` | a validation aimed at a crate that does not exist |
| no parallel segment contains two real hidden module-root edits | a `src/lib.rs` / `mod.rs` edit two agents would race on (suppressed when the module already exists or another task pre-declares both the module and its root) |

Wave-table notation the review understands: `→` or `->` separates **sequential** steps; `,` and `{…}` inside one step denote **parallel** tasks. Rows may be prefixed `W`, `EW` or `Wave`, and an id may be a range (`T010–T013`).

Sequencing of a shared file is never derived from task ids. The repository convention is to allocate new tasks last, so `T084` may legitimately execute before `T053`; ordering is therefore read from the declared wave table and, with `--graph`, compared against the compiled graph.

The report lists every check with `examined=<n>, findings=<n>`. `examined=0` means the check did not run — that is not a pass, and the report says so explicitly.

What the review cannot see, and therefore does not prove: semantic coupling that does not share a file (for example one task needing a counter another task introduces in a different module). Treat a PASS as "no structural defect", not as "ready to execute"; the compiled graph and the first execution wave remain the last check.

## Validation rules

The **pre-flight review** (step 0) must fail when:

- a task appears in the task list but in no proposed wave, or twice in one wave;
- a dependency is not strictly earlier than its dependent in the proposed order;
- two tasks in the same parallel segment share or nest a write scope;
- a file written by more than one task is missing from the exclusive-resources table;
- a write scope is a directory (trailing `/`, or a last path segment with no file extension and not a known extension-less file name; globs exempt) or repository-wide;
- a declared path under `tests/` is not `tests/<name>.rs` or `tests/<name>/main.rs`;
- two tasks in one parallel segment imply the same module root that no task declares;
- a task is marked `[P]` without a declared write scope.

The **compiler** must fail when:

- a task has no `taskmeta` (neither inline nor fenced);
- a dependency references an unknown task;
- the dependency graph contains a cycle;
- two tasks in the same execution wave have overlapping write scopes;
- a task is marked parallel but has no declared write scope;
- an exclusive resource is claimed concurrently;
- a task depends on itself.

The compiler warns when:

- estimated duration exceeds 60 minutes;
- maximum attempts exceeds 2;
- a write scope is repository-wide;
- `[P]` disagrees with dependency or scope analysis.

## Output contract

`task-graph.json` contains:

- `feature` — the id taken from a `specs/<id>/` path, else the parent directory name;
- `compiler_version` — the tool's own format version;
- `source`, `valid`, `tasks`, `waves`, `errors`, `warnings`;
- `generated_at` — ISO-8601 with offset, omitted under `--deterministic`. Note
  that `source` is the path as given, so `--deterministic` is byte-stable for the
  same invocation, not across platforms or absolute/relative forms;
- `conflicts[]` — one record per deferral the packer actually made:
  `{a, b, kind, resource, wave_a, wave_b}`, with `kind` either `write_scope` or
  `exclusive_resource`. A record is a deferral *attempt*, so a task pushed back
  twice appears in two records — count distinct `b` values, not records;
- `exclusive_resource_conflicts[]` — the `exclusive_resource` subset, published
  separately because the contract names it separately.

The same conflict list appears in `validation-report.md`, so the human report and
the machine artifact cannot disagree.

## Delta review

```bash
python scripts/preflight_review.py path/to/tasks.md --delta origin/develop
```

`--delta <ref>` reviews only the tasks whose parsed metadata changed since `ref`,
plus every task that shares a write scope with one of them. The base revision is
read with `git show <ref>:<path>` and parsed by the same parser, so a reformatted
file reports zero changed tasks while a moved `depends_on` value does not hide.

Three rules matter:

- The report states `reviewed N of M tasks (delta vs <ref>)` and marks placement
  as partial. A delta pass is never a full pass.
- Delta narrows the **per-task** checks only. The plan-level invariants —
  placement, dependency order, parallel disjointness — are always evaluated over
  the whole plan, and the per-file checks report whenever a changed task is
  involved. Cross-task context (unknown dependencies, test targets, module-root
  suppression) is never filtered either, so a delta run cannot turn a FAIL into a
  PASS.
- A delta run writes `pre-flight-review.delta.md`; the canonical full report is
  never overwritten by a reduced-scope run.
- A ref beginning with `-` is rejected before it reaches git.
- An unusable ref — unknown revision, file absent at that ref, no git repository,
  no git binary — exits 2 with a message naming the ref. It never degrades into a
  silent full review and never reports a pass.

Known limitation: a removed task is counted as changed and its former write-scope
neighbours are reviewed, but a defect in an unchanged task that depends on a
changed one is not re-reported.

## Gate commands

Run both before handing the output to a scheduler:

```bash
python scripts/fixtures/run_fixtures.py
python scripts/preflight_review.py path/to/tasks.md --graph path/to/generated/task-graph.json
```

For a targeted re-check after a small edit, use `--delta` (see above) and read
the scope line before trusting a quiet report.

The fixture runner is the regression gate for the compiler and the preflight
together; it fails as a unit if either tool drifts.

Do not infer that two tasks are safe merely because Spec Kit marks both `[P]`. Parallel safety is derived from dependencies, write scopes, and exclusive resources.
