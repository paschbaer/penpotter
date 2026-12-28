# Spec Kit parallel task metadata contract

The compiler accepts two metadata schemes. The **native inline scheme** is the
default and matches how `specs/<id>/tasks.md` is written. The **fenced scheme**
is an alternate with a richer field set.

## Native inline scheme (primary)

Add one `taskmeta:` line immediately below each task line:

```markdown
- [ ] T004 [P] [US1] Create 18 stub crates + xtask stub

  - taskmeta: files=[crates/*/Cargo.toml, crates/*/src/lib.rs, xtask/src/main.rs] deps=[T001] exclusive=[root Cargo.toml] est=45m
```

Fields (space-separated `key=value` tokens):

| Field | Required | Meaning |
|---|---:|---|
| `files` | yes | Write scope — files/globs the task may modify. Use `[]` when none. |
| `deps` | yes | Task IDs that must complete first. Use `[]` when empty. Supports ranges: `T024–T029` expands to `T024..T029`. |
| `exclusive` | no | Logical resources that cannot be changed concurrently (e.g. `root Cargo.toml`, `migrations/`). A comma-free bracket body is one resource name (e.g. `exclusive=[xtask rules]`). |
| `est` | yes | Estimated minutes, `NNm` (e.g. `est=30m`). |

List values inside `[...]` are comma-separated; a bracketed body with no comma
is treated as a single item.

The compiler normalizes these to the canonical keys below before writing the
graph: `files` → `write_scope`, `deps` → `depends_on`,
`exclusive` → `exclusive_resources`, `est` → `estimated_minutes`. Missing
optional fields default to: `read_scope=[]`, `validation=[]`,
`agent_profile=rust-builder`, `max_attempts=2`, `non_goals=[]`.

The fenced scheme additionally understands two advisory keys that the inline
scheme has no slot for:

| Key | Meaning |
|---|---|
| `agent_profile` | the executor profile; a profile whose final hyphen segment is `test` marks the task as a test task |
| `acceptance_test` | `true` suppresses the "test runs after its implementation" warning for that task |

## Fenced scheme (alternate)

Add a fenced `taskmeta` block immediately below each task line:

```markdown
- [ ] T004 [P] [US1] Implement GoalFirstStrategy in `crates/forge-clearthought/src/methods/goal_first.rs`

  ```taskmeta
  depends_on: [T001, T003]
  write_scope:
    - crates/forge-clearthought/src/methods/goal_first.rs
  read_scope:
    - crates/forge-decision/**
    - specs/004-clearthought/contracts/**
  exclusive_resources:
    - forge-clearthought-method-registry
  validation:
    - cargo test -p forge-clearthought goal_first
    - cargo clippy -p forge-clearthought --all-targets -- -D warnings
  agent_profile: rust-builder
  estimated_minutes: 30
  max_attempts: 2
  non_goals:
    - Do not change public decision contracts.
    - Do not add MCP integration.
  ```
```

The parser supports a deliberately small YAML subset: inline arrays and
indented string lists. Avoid nested mappings.

## Tolerated input forms

The reader is more forgiving than the writer. These forms are accepted:

| Form | Notes |
|---|---|
| a fence opened with plain `taskmeta` | the canonical fence opener |
| a fence opened with any single info-string token before `taskmeta` (for example `yaml taskmeta`) | parsed identically |
| wave-row prefix `W`, `EW` or `Wave` | the row must keep its pipe-table shape; prose starting with `Wave` is never a row |
| padded table cells | parsed like any other row |
| `T010–T013` (en dash, hyphen or em dash) | expanded in wave rows **and** in `depends_on`, by one shared rule |

A fence that mentions a taskmeta key but is not opened as shown above produces
a warning naming its line number, and the task is still reported as missing
metadata. The warning is a near miss, not a pass.

The compiler always emits `W` rows and never emits a range, so a generated
table is unambiguous.
