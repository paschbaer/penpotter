<!--
FROZEN FIXTURE - do not regenerate.

Source: specs/025-forge-knowledge-runtime/tasks.md at commit b20e23d3.
Purpose: non-regression guard. The live plan was reordered in b6ec0c61 so that
T053 precedes T084, which means numeric and execution order agree again and this
plan no longer reproduces the original false alarm. It is kept here to prove the
fixed preflight stays silent on a real 89-task plan. The defect itself is pinned
by shared-file-numeric-inversion.tasks.md. Never update this file from the live plan.
-->
# Tasks: Forge Knowledge Runtime

**Input**: Design documents from `specs/025-forge-knowledge-runtime/`

**Prerequisites**: `spec.md` (58 FRs, 24 SCs, 7 user stories), `plan.md` (architecture, data model, contracts and research folded in). No separate `research.md`, `data-model.md` or `contracts/` files exist by operator decision.

**Tests**: TDD is a hard requirement. Every behaviour task is preceded by failing tests; BDD scenarios map 1:1 to the spec's acceptance scenarios. Tests live in separate files (integration tests under `tests/`; the only private-function exception is a separate `<module>_tests.rs` file). Every new `.rs` file stays below 501 LOC.

**Organization**: Tasks are grouped by user story and mapped onto the plan's delivery phases `P0`–`P7`. Execution waves (`W1`–`Wn`) are derived from the dependency graph and are **not** the delivery phases.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no incomplete dependencies).
- **[Story]**: US1–US7 for story phases; setup/foundational/polish tasks carry no story label.
- Every implementation task is followed by a `taskmeta` block (dependencies, write scope, validation, profile, estimate, attempts, non-goals).

## Wave Map

Compiled from the task dependency graph; `generated/execution-waves.md` is authoritative and this table mirrors it. Execution waves are labelled `W1`–`W23` (the preflight parser requires the `| W<n> |` row format); the plan's `P0`–`P7` are delivery phases and unrelated to these numbers.

| Execution wave | Tasks (parallel within a row) |
|---|---|
| W1 | T001 |
| W2 | T002, T003, T004, T005, T006, T007, T008 |
| W3 | T009, T011 |
| W4 | T010 |
| W5 | T012 |
| W6 | T013 |
| W7 | T014, T015, T019 |
| W8 | T016, T020, T087 |
| W9 | T017 |
| W10 | T018, T021, T045, T053 |
| W11 | T022, T023, T024, T025, T033, T034, T035, T040, T041, T044, T046, T052, T059, T060, T065, T066, T076, T077 |
| W12 | T026, T036, T047, T061, T088 |
| W13 | T027, T038, T058, T062, T064 |
| W14 | T028, T031, T037, T048, T063, T067 |
| W15 | T029, T030, T032, T039, T049, T083 |
| W16 | T042, T068, T070, T082, T084, T089 |
| W17 | T043, T050, T069, T071, T085 |
| W18 | T051, T054, T072, T086 |
| W19 | T055, T057, T073 |
| W20 | T056, T074 |
| W21 | T075 |
| W22 | T079 |
| W23 | T078, T080, T081 |

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Workspace, gates and fixtures. No user story work starts before T008.

- [ ] T001 Create the insight workspace skeleton: root manifest, toolchain pin and all 11 crate manifests (lib + bin targets) with their dependency edges and empty module roots

```taskmeta
depends_on: []
write_scope: ["insight/Cargo.toml", "insight/rust-toolchain.toml", "insight/crates/insight-contracts/Cargo.toml", "insight/crates/insight-contracts/src/lib.rs", "insight/crates/insight-config/Cargo.toml", "insight/crates/insight-config/src/lib.rs", "insight/crates/insight-ports/Cargo.toml", "insight/crates/insight-ports/src/lib.rs", "insight/crates/insight-store-surreal/Cargo.toml", "insight/crates/insight-store-surreal/src/lib.rs", "insight/crates/insight-evidence/Cargo.toml", "insight/crates/insight-evidence/src/lib.rs", "insight/crates/insight-retrieval/Cargo.toml", "insight/crates/insight-retrieval/src/lib.rs", "insight/crates/insight-engine/Cargo.toml", "insight/crates/insight-engine/src/lib.rs", "insight/crates/insight-core/Cargo.toml", "insight/crates/insight-core/src/lib.rs", "insight/crates/insight-api/Cargo.toml", "insight/crates/insight-api/src/lib.rs", "insight/crates/insight-mcp-server/Cargo.toml", "insight/crates/insight-mcp-server/src/main.rs", "insight/crates/insight-mcp-server/src/lib.rs", "insight/crates/insight-e2e/Cargo.toml", "insight/crates/insight-e2e/src/lib.rs"]
validation: ["cargo metadata --format-version 1 > /dev/null", "cargo check --workspace --all-targets"]
agent_profile: rust-workspace
estimated_minutes: 45
max_attempts: 2
non_goals: ["no business logic; empty module roots only"]
```
- [ ] T002 [P] Add the Guidance-analogous layer gate in `insight/scripts/check_layers.py`

```taskmeta
depends_on: [T001]
write_scope: ["insight/scripts/check_layers.py"]
validation: ["python insight/scripts/check_layers.py --metadata insight/metadata.json"]
agent_profile: rust-tooling
estimated_minutes: 30
max_attempts: 2
non_goals: ["no crate code changes"]
```
- [ ] T003 [P] Add the new-files-only size gate in `insight/scripts/check_file_size.py` (`--changed-only`, `--max 500`)

```taskmeta
depends_on: [T001]
write_scope: ["insight/scripts/check_file_size.py"]
validation: ["python insight/scripts/check_file_size.py --max 500 --changed-only"]
agent_profile: rust-tooling
estimated_minutes: 30
max_attempts: 2
non_goals: ["must not scan pre-existing files"]
```
- [ ] T004 [P] Add the catalog generator `insight/scripts/generate_tool_catalog.py` and the generated `insight/test-fixtures/tool-catalog.json` (20 tools)

```taskmeta
depends_on: [T001]
write_scope: ["insight/scripts/generate_tool_catalog.py", "insight/test-fixtures/tool-catalog.json"]
validation: ["python insight/scripts/generate_tool_catalog.py --check"]
agent_profile: rust-tooling
estimated_minutes: 30
max_attempts: 2
non_goals: ["no hand-edited catalog"]
```
- [ ] T005 [P] Build the parity harness `insight/test-fixtures/parity/` and capture the TS oracle with `EMMS_DISABLE_EMBEDDINGS=1`

```taskmeta
depends_on: [T001]
write_scope: ["insight/test-fixtures/parity/fixtures.json"]
validation: ["ls insight/test-fixtures/parity/*.json"]
agent_profile: rust-tooling
estimated_minutes: 45
max_attempts: 2
non_goals: ["no semantic-arm fixtures"]
```
- [ ] T006 [P] Add BDD harness crates and generate `insight/metadata.json` for the layer gate

```taskmeta
depends_on: [T001]
write_scope: ["insight/crates/insight-e2e/Cargo.toml", "insight/crates/insight-e2e/src/lib.rs", "insight/metadata.json"]
validation: ["cargo metadata --format-version 1 > insight/metadata.json"]
agent_profile: rust-workspace
estimated_minutes: 30
max_attempts: 2
non_goals: ["no production code"]
```
- [ ] T007 [P] Record the reference-environment baseline in `insight/docs/reference-environment.md`

```taskmeta
depends_on: [T001]
write_scope: ["insight/docs/reference-environment.md"]
validation: ["test -s insight/docs/reference-environment.md"]
agent_profile: docs
estimated_minutes: 15
max_attempts: 2
non_goals: ["no benchmark runs"]
```
- [ ] T008 Add shared workspace lints and dependency pins in `insight/Cargo.toml` and `insight/rust-toolchain.toml`

```taskmeta
depends_on: [T001]
write_scope: ["insight/Cargo.toml", "insight/rust-toolchain.toml"]
validation: ["cargo check --workspace"]
agent_profile: rust-workspace
estimated_minutes: 30
max_attempts: 2
non_goals: ["no crate implementations"]
```









---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Contracts, ports, SurrealDB schema, identity/alias and retrieval. Blocks all user stories.

**⚠️ CRITICAL**: No user story work can begin until T021 is complete.

- [ ] T009 [P] Implement the error catalog, ids, and the 15-state machine in `insight/crates/insight-contracts/src/`

```taskmeta
depends_on: [T008]
write_scope: ["insight/crates/insight-contracts/src/lib.rs", "insight/crates/insight-contracts/src/error.rs", "insight/crates/insight-contracts/src/ids.rs", "insight/crates/insight-contracts/src/state.rs"]
validation: ["cargo test -p insight-contracts"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no I/O"]
```
- [ ] T010 [P] Implement episode/lesson/knowledge/relation types in `insight/crates/insight-contracts/src/`

```taskmeta
depends_on: [T009]
write_scope: ["insight/crates/insight-contracts/src/lib.rs", "insight/crates/insight-contracts/src/experience.rs", "insight/crates/insight-contracts/src/knowledge.rs", "insight/crates/insight-contracts/src/relation.rs"]
validation: ["cargo test -p insight-contracts"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no adapter code"]
```
- [ ] T011 [P] Implement store/embedding/ranking configuration and defaults in `insight/crates/insight-config/src/`

```taskmeta
depends_on: [T008]
write_scope: ["insight/crates/insight-config/src/lib.rs", "insight/crates/insight-config/src/store.rs", "insight/crates/insight-config/src/embedding.rs", "insight/crates/insight-config/src/ranking.rs"]
validation: ["cargo test -p insight-config"]
agent_profile: rust-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no secrets in defaults"]
```
- [ ] T012 [P] Define `IdentityRepository`, `SessionRepository`, `CheckpointRepository`, `EventRepository` traits in `insight/crates/insight-ports/src/`

```taskmeta
depends_on: [T009, T010]
write_scope: ["insight/crates/insight-ports/src/lib.rs", "insight/crates/insight-ports/src/identity.rs", "insight/crates/insight-ports/src/journal.rs"]
validation: ["cargo test -p insight-ports"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no SurrealDB dependency"]
```
- [ ] T013 [P] Define experience/knowledge/retrieval/audit/idempotency traits in `insight/crates/insight-ports/src/`

```taskmeta
depends_on: [T009, T010]
write_scope: ["insight/crates/insight-ports/src/lib.rs", "insight/crates/insight-ports/src/experience.rs", "insight/crates/insight-ports/src/knowledge.rs", "insight/crates/insight-ports/src/retrieval.rs"]
validation: ["cargo test -p insight-ports"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no SurrealDB dependency"]
```
- [ ] T014 [P] Implement in-memory doubles for all ports in `insight/crates/insight-ports/src/testing/`

```taskmeta
depends_on: [T012, T013]
write_scope: ["insight/crates/insight-ports/src/lib.rs", "insight/crates/insight-ports/src/testing/mod.rs", "insight/crates/insight-ports/src/testing/doubles.rs"]
validation: ["cargo test -p insight-ports"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no production adapter"]
```
- [ ] T015 Implement the SurrealDB schema, migrations, `schema_version`, and migration lock in `insight/crates/insight-store-surreal/src/`

```taskmeta
depends_on: [T011, T012, T013]
write_scope: ["insight/crates/insight-store-surreal/src/lib.rs", "insight/crates/insight-store-surreal/src/schema.rs", "insight/crates/insight-store-surreal/src/migration.rs", "insight/crates/insight-store-surreal/src/schema_version.rs"]
validation: ["cargo test -p insight-store-surreal"]
agent_profile: rust-store
estimated_minutes: 45
max_attempts: 2
non_goals: ["no daemon lifecycle"]
```
- [ ] T016 Implement identity/workflow/episode/checkpoint adapters in `insight/crates/insight-store-surreal/src/`

```taskmeta
depends_on: [T015]
write_scope: ["insight/crates/insight-store-surreal/src/lib.rs", "insight/crates/insight-store-surreal/src/identity.rs", "insight/crates/insight-store-surreal/src/workflow.rs", "insight/crates/insight-store-surreal/src/episode.rs"]
validation: ["cargo test -p insight-store-surreal"]
agent_profile: rust-store
estimated_minutes: 45
max_attempts: 2
non_goals: ["no cross-database query"]
```
- [ ] T017 Implement evidence/lesson/knowledge/relation/audit adapters in `insight/crates/insight-store-surreal/src/`

```taskmeta
depends_on: [T015]
write_scope: ["insight/crates/insight-store-surreal/src/lib.rs", "insight/crates/insight-store-surreal/src/evidence.rs", "insight/crates/insight-store-surreal/src/lesson.rs", "insight/crates/insight-store-surreal/src/knowledge.rs"]
validation: ["cargo test -p insight-store-surreal"]
agent_profile: rust-store
estimated_minutes: 45
max_attempts: 2
non_goals: ["no blob storage in the DB"]
```
- [ ] T018 Implement identity resolution and alias read-access semantics (old data readable; one database opened) in `insight/crates/insight-store-surreal/src/identity.rs`

```taskmeta
depends_on: [T016]
write_scope: ["insight/crates/insight-store-surreal/src/lib.rs", "insight/crates/insight-store-surreal/src/identity.rs", "insight/crates/insight-store-surreal/tests/identity.rs"]
validation: ["cargo test -p insight-store-surreal identity"]
agent_profile: rust-store
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implicit alias read"]
```
- [ ] T019 Implement normalization, signatures, full-text query building and ranking in `insight/crates/insight-retrieval/src/`

```taskmeta
depends_on: [T011, T013]
write_scope: ["insight/crates/insight-retrieval/src/lib.rs", "insight/crates/insight-retrieval/src/normalize.rs", "insight/crates/insight-retrieval/src/signature.rs", "insight/crates/insight-retrieval/src/fulltext.rs", "insight/crates/insight-retrieval/src/ranking.rs"]
validation: ["cargo test -p insight-retrieval"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no SurrealDB dependency"]
```
- [ ] T020 [P] Implement the `EmbeddingProvider` port and `NoopEmbedding` in `insight/crates/insight-retrieval/src/semantic.rs`

```taskmeta
depends_on: [T019]
write_scope: ["insight/crates/insight-retrieval/src/lib.rs", "insight/crates/insight-retrieval/src/semantic.rs"]
validation: ["cargo test -p insight-retrieval semantic"]
agent_profile: rust-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no native ONNX dependency"]
```
- [ ] T021 Verify the foundational gates: layer, file-size, schema migration and ranking parity

```taskmeta
depends_on: [T002, T003, T015, T016, T017, T019, T020, T087]
write_scope: []
validation: ["cargo test --workspace", "cargo test -p insight-retrieval --test parity_ranking", "python insight/scripts/check_layers.py --metadata insight/metadata.json", "python insight/scripts/check_file_size.py --max 500 --changed-only"]
agent_profile: rust-workspace
estimated_minutes: 45
max_attempts: 2
non_goals: ["no user-story code"]
```














> T083–T087 use fresh IDs so that no existing task has to be renumbered; the compiler derives their execution position from `depends_on`.

- [ ] T087 [P] Build the ranking-parity test that compares Rust ranking order and membership against the frozen TypeScript oracle (semantic arm off)

```taskmeta
depends_on: [T005, T019]
write_scope: ["insight/crates/insight-retrieval/tests/parity_ranking.rs"]
validation: ["cargo test -p insight-retrieval --test parity_ranking"]
agent_profile: rust-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no oracle regeneration", "no numeric score equality"]
```

---

## Phase 2b: Insight facade, API and MCP server

**Purpose**: The Guidance-analogous `core` → `api` → `mcp-server` layering. Grouped by architecture layer, not execution order: the compiler places this phase after the bausteine (Phase 2) and the engine/views work of US3–US6, because `insight-core` re-exports all of them.

- [ ] T083 Build the `insight-core` facade: re-export the bausteine and the SurrealDB adapter, nothing else

```taskmeta
depends_on: [T010, T011, T014, T018, T020, T044, T047, T062, T064, T067]
write_scope: ["insight/crates/insight-core/src/lib.rs", "insight/crates/insight-core/src/prelude.rs"]
validation: ["cargo test -p insight-core"]
agent_profile: rust-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no new domain logic", "no adapter construction inside the facade"]
```
- [ ] T084 Build the `insight-api` v1 facade: `Api::build`/`Api::call`, the ten typed family functions (`capture_*` ×3, `attach_artifact`, `plan_validation`, `propose_solution`, `finalize`, `lesson_history`, `knowledge_query`, `record_feedback`), canonical errors, audit hook and the frozen catalog surface

```taskmeta
depends_on: [T083, T053]
write_scope: ["insight/crates/insight-api/src/lib.rs", "insight/crates/insight-api/src/api.rs", "insight/crates/insight-api/src/api/experience.rs", "insight/crates/insight-api/src/api/knowledge.rs", "insight/crates/insight-api/src/error.rs", "insight/crates/insight-api/src/catalog.rs", "insight/crates/insight-api/src/audit.rs"]
validation: ["cargo test -p insight-api"]
agent_profile: rust-api
estimated_minutes: 60
max_attempts: 2
non_goals: ["no MCP framing", "no direct store access", "no re-implementation of the families"]
```
- [ ] T085 Build the `insight-mcp-server` crate scaffold as a lib + bin pair with stdio and axum HTTP transports wired to `insight-api`

```taskmeta
depends_on: [T084]
write_scope: ["insight/crates/insight-mcp-server/src/lib.rs", "insight/crates/insight-mcp-server/src/main.rs", "insight/crates/insight-mcp-server/src/server.rs", "insight/crates/insight-mcp-server/src/transport_stdio.rs", "insight/crates/insight-mcp-server/src/transport_http.rs"]
validation: ["cargo check -p insight-mcp-server"]
agent_profile: rust-api
estimated_minutes: 45
max_attempts: 2
non_goals: ["no tool handlers in the scaffold"]
```
- [ ] T086 Implement the twenty MCP tool handlers (`workflow_*` ×3, `experience_*` ×11, `validation_*` ×2, `artifact_attach`, `lesson_*` ×2, `setup_insight`) and the frozen-catalog contract test

```taskmeta
depends_on: [T085, T053, T004]
write_scope: ["insight/crates/insight-mcp-server/src/lib.rs", "insight/crates/insight-mcp-server/src/tools/mod.rs", "insight/crates/insight-mcp-server/src/tools/workflow.rs", "insight/crates/insight-mcp-server/src/tools/experience.rs", "insight/crates/insight-mcp-server/src/tools/validation.rs", "insight/crates/insight-mcp-server/src/tools/lesson.rs", "insight/crates/insight-mcp-server/src/tools/artifact.rs", "insight/crates/insight-mcp-server/src/tools/setup.rs", "insight/crates/insight-mcp-server/tests/tool_catalog_contract.rs"]
validation: ["cargo test -p insight-mcp-server", "python insight/scripts/generate_tool_catalog.py --check"]
agent_profile: rust-api
estimated_minutes: 60
max_attempts: 2
non_goals: ["no schema additions", "no second catalog source"]
```

---

## Phase 3: User Story 1 - Durable execution history across restarts (Priority: P1) 🎯 MVP

**Goal**: Sessions, events and checkpoints survive restarts; recovery classes are defined; SQLite history migrates once.

**Independent Test**: Kill a session mid-turn, restart, verify ordered history, interrupted marker and recovery classification.

### Tests for User Story 1 (write first, expect failure)

- [ ] T022 [P] [US1] BDD scenarios for ordered recovery and interrupted turns in `rust/crates/forge-sessions/tests/bdd_us1_durable_history.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-sessions/tests/bdd_us1_durable_history.rs"]
validation: ["cargo test -p forge-sessions --test bdd_us1_durable_history"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T023 [P] [US1] BDD scenario for mid-turn store loss in `rust/crates/forge-acp/tests/bdd_us1_store_loss.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-acp/tests/bdd_us1_store_loss.rs"]
validation: ["cargo test -p forge-acp --test bdd_us1_store_loss"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T024 [P] [US1] Recovery-class scenarios (`resumed`/`recovered`/`not_recoverable`) in `rust/crates/forge-sessions/tests/bdd_us1_recovery_classes.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-sessions/tests/bdd_us1_recovery_classes.rs"]
validation: ["cargo test -p forge-sessions --test bdd_us1_recovery_classes"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T025 [P] [US1] Migration idempotence and interrupted-migration tests in `rust/crates/forge-sessions/tests/integration_us1_migration.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-sessions/tests/integration_us1_migration.rs"]
validation: ["cargo test -p forge-sessions --test integration_us1_migration"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```

### Implementation for User Story 1

- [ ] T026 [US1] Define `SessionEventStore`, `CheckpointStore`, `ContractJournal`, `EvidenceMetadataStore` port traits in `rust/crates/forge-sessions/src/port.rs` and `rust/crates/forge-store/src/port.rs`

```taskmeta
depends_on: [T022, T023, T024, T025]
write_scope: ["rust/crates/forge-sessions/src/lib.rs", "rust/crates/forge-sessions/src/port.rs", "rust/crates/forge-store/src/lib.rs", "rust/crates/forge-store/src/port.rs"]
validation: ["cargo check -p forge-sessions -p forge-store"]
agent_profile: forge-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no adapter implementation"]
```
- [ ] T027 [US1] Implement `SurrealJournalAdapter` with a dedicated runtime thread, transactional sequence allocation and digest chain in `rust/crates/forge-sessions/src/surreal_store.rs`

```taskmeta
depends_on: [T026]
write_scope: ["rust/crates/forge-sessions/src/lib.rs", "rust/crates/forge-sessions/src/surreal_store.rs"]
validation: ["cargo test -p forge-sessions surreal"]
agent_profile: forge-store
estimated_minutes: 45
max_attempts: 2
non_goals: ["no migration tool"]
```
- [ ] T028 [US1] Wire the adapter at the composition root and keep the SQLite rollback adapter in `rust/crates/forge-cli/src/chat.rs` and `rust/crates/forge-api/src/composition.rs`

```taskmeta
depends_on: [T027]
write_scope: ["rust/crates/forge-cli/src/chat.rs", "rust/crates/forge-api/src/composition.rs"]
validation: ["cargo test -p forge-cli --lib"]
agent_profile: forge-cli
estimated_minutes: 45
max_attempts: 2
non_goals: ["no behaviour change beyond the store"]
```
- [ ] T029 [US1] Verify golden ACP fixture byte-identity after the cutover in `rust/crates/forge-acp/tests/golden_fixture.rs`

```taskmeta
depends_on: [T028]
write_scope: ["rust/crates/forge-acp/tests/golden_fixture.rs"]
validation: ["cargo test -p forge-acp --test golden_fixture"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no fixture updates"]
```
- [ ] T030 [US1] Implement the one-time SQLite→SurrealDB migration tool in `rust/crates/forge-cli/src/migrate.rs`

```taskmeta
depends_on: [T028, T025]
write_scope: ["rust/crates/forge-cli/src/migrate.rs"]
validation: ["cargo test -p forge-cli migrate"]
agent_profile: forge-cli
estimated_minutes: 45
max_attempts: 2
non_goals: ["no dual-write"]
```
- [ ] T031 [US1] Implement mid-turn store-loss handling (`store_unavailable`, episode `UNRESOLVED`, no ack) in `rust/crates/forge-acp/src/prompt.rs`

```taskmeta
depends_on: [T023, T027]
write_scope: ["rust/crates/forge-acp/src/prompt.rs"]
validation: ["cargo test -p forge-acp --test bdd_us1_store_loss"]
agent_profile: forge-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no silent retry"]
```
- [ ] T032 [US1] Record compatibility decisions CD-1..CD-3 in `docs/adr/`

```taskmeta
depends_on: [T028, T031]
write_scope: ["docs/adr/025-compatibility-decisions.md"]
validation: ["test -s docs/adr/025-compatibility-decisions.md"]
agent_profile: docs
estimated_minutes: 30
max_attempts: 2
non_goals: ["no code changes"]
```

- [ ] T089 [US1] Retire the SQLite journal path: remove the rollback wiring and make `acp_store.rs`, `durable.rs` and `forge-store/src/journal.rs` read-only shims unreachable from production (FR-053)

```taskmeta
depends_on: [T029, T030]
write_scope: ["rust/crates/forge-sessions/src/acp_store.rs", "rust/crates/forge-sessions/src/durable.rs", "rust/crates/forge-store/src/journal.rs", "rust/crates/forge-cli/src/chat.rs", "rust/crates/forge-api/src/composition.rs", "docs/adr/025-sqlite-retirement.md"]
validation: ["cargo test -p forge-sessions -p forge-store -p forge-cli", "test -s docs/adr/025-sqlite-retirement.md"]
agent_profile: forge-store
estimated_minutes: 45
max_attempts: 2
non_goals: ["no deletion of historical data files", "no behaviour change on the SurrealDB path"]
```

> T089 uses a fresh ID to avoid renumbering; execution order is P5h (after the migration and the golden-fixture verification).

- [ ] T082 [US1] Implement the evidence orphan-GC pass (30-day window, refcount zero, report-only first pass, delete on second, dry-run report) in `rust/crates/forge-evidence/src/gc.rs`

```taskmeta
depends_on: [T030, T044]
write_scope: ["rust/crates/forge-evidence/src/lib.rs", "rust/crates/forge-evidence/src/gc.rs", "rust/crates/forge-evidence/tests/w5_evidence_orphan_gc.rs"]
validation: ["cargo test -p forge-evidence --test w5_evidence_orphan_gc"]
agent_profile: forge-store
estimated_minutes: 45
max_attempts: 2
non_goals: ["no deletion on the first pass"]
```

> T082 uses a fresh ID to avoid renumbering; execution order is P5f (after T030 and T044).












---

## Phase 4: User Story 2 - Repository-scoped knowledge across worktrees (Priority: P1)

**Goal**: History and knowledge are repository-scoped, worktree-independent, isolated and concurrency-safe.

**Independent Test**: Record in worktree A, read from worktree B; assert absence in another repository; stale writes rejected.

- [ ] T033 [P] [US2] BDD repo-scope scenarios in `rust/crates/forge-sessions/tests/bdd_us2_repo_scope.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-sessions/tests/bdd_us2_repo_scope.rs"]
validation: ["cargo test -p forge-sessions --test bdd_us2_repo_scope"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T034 [P] [US2] Multi-process worktree scenarios in `rust/crates/forge-cli/tests/bdd_us2_multi_process.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-cli/tests/bdd_us2_multi_process.rs"]
validation: ["cargo test -p forge-cli --test bdd_us2_multi_process"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T035 [P] [US2] Two-repository negative test (query and direct id) in `rust/crates/forge-sessions/tests/integration_us2_isolation.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-sessions/tests/integration_us2_isolation.rs"]
validation: ["cargo test -p forge-sessions --test integration_us2_isolation"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T036 [US2] Implement worktree discovery and repository-identity resolution in `rust/crates/forge-core/src/identity.rs`

```taskmeta
depends_on: [T033, T034]
write_scope: ["rust/crates/forge-core/src/identity.rs"]
validation: ["cargo test -p forge-core identity"]
agent_profile: forge-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no path-based identity"]
```
- [ ] T037 [US2] Implement concurrent-write and stale-revision rejection in `rust/crates/forge-sessions/src/surreal_store.rs`

```taskmeta
depends_on: [T027, T036]
write_scope: ["rust/crates/forge-sessions/src/surreal_store.rs"]
validation: ["cargo test -p forge-sessions revision"]
agent_profile: forge-store
estimated_minutes: 30
max_attempts: 2
non_goals: ["no last-writer-wins"]
```
- [ ] T038 [US2] Implement store-authority single-instance election and auto-start in `rust/crates/forge-cli/src/daemon.rs`

```taskmeta
depends_on: [T036]
write_scope: ["rust/crates/forge-cli/src/daemon.rs"]
validation: ["cargo test -p forge-cli daemon"]
agent_profile: forge-cli
estimated_minutes: 45
max_attempts: 2
non_goals: ["no silent fallback"]
```
- [ ] T039 [US2] Implement cross-worktree visibility measurement (<5 s) in `rust/crates/forge-cli/tests/integration_us2_visibility.rs`

```taskmeta
depends_on: [T036, T037, T038]
write_scope: ["rust/crates/forge-cli/tests/integration_us2_visibility.rs"]
validation: ["cargo test -p forge-cli --test integration_us2_visibility"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no cross-repo data"]
```
- [ ] T040 [US2] Implement alias negative + positive tests (old data readable, no cross-DB read) in `insight/crates/insight-store-surreal/tests/alias.rs`

```taskmeta
depends_on: [T018]
write_scope: ["insight/crates/insight-store-surreal/tests/alias.rs"]
validation: ["cargo test -p insight-store-surreal --test alias"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implicit cross-DB query"]
```









---

## Phase 5: User Story 3 - Automatic experience capture without agent tools (Priority: P2)

**Goal**: Forge records observations, attempts and validation evidence from internal hooks; episodes finalize at the session/task boundary; no model tool is added.

**Independent Test**: A failing tool and a later test run produce an observation, an attempt and a validation record without a model call.

- [ ] T041 [P] [US3] BDD engine capture scenarios (against the in-memory doubles) in `insight/crates/insight-engine/tests/bdd_us3_capture.rs`

```taskmeta
depends_on: [T021]
write_scope: ["insight/crates/insight-engine/tests/bdd_us3_capture.rs"]
validation: ["cargo test -p insight-engine --test bdd_us3_capture"]
agent_profile: rust-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T042 [P] [US3] BDD Forge capture-hook scenarios (against a fake capture sink) in `rust/crates/forge-agent/tests/bdd_us3_capture_hooks.rs`

```taskmeta
depends_on: [T021, T049]
write_scope: ["rust/crates/forge-agent/tests/bdd_us3_capture_hooks.rs"]
validation: ["cargo test -p forge-agent --test bdd_us3_capture_hooks"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T043 [P] [US3] Split SC-019 tests: P3 event test + P6 operator-notice test (`bdd_us3_capture.rs`, `bdd_us3_capture_hooks.rs`)

```taskmeta
depends_on: [T041, T042]
write_scope: ["insight/crates/insight-engine/tests/bdd_us3_capture.rs", "rust/crates/forge-agent/tests/bdd_us3_capture_hooks.rs"]
validation: ["cargo test -p insight-engine --test bdd_us3_capture", "cargo test -p forge-agent --test bdd_us3_capture_hooks"]
agent_profile: multi-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T044 [US3] Implement `insight-evidence` blob store, secret detection/redaction (FR-057), hash verification and size bound in `insight/crates/insight-evidence/src/`

```taskmeta
depends_on: [T021]
write_scope: ["insight/crates/insight-evidence/src/lib.rs", "insight/crates/insight-evidence/src/blob.rs", "insight/crates/insight-evidence/src/redaction.rs"]
validation: ["cargo test -p insight-evidence"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no blobs in the database"]
```
- [ ] T045 [US3] Implement the experience engine (workflow/episode/observation/attempt/hypothesis/validation) and own the engine's module registration: declare `capture`, `finalize`, `consolidation`, `knowledge`, `views`, `retrieval` and create their empty module roots in `insight/crates/insight-engine/src/`

```taskmeta
depends_on: [T012, T013, T016]
write_scope: ["insight/crates/insight-engine/src/lib.rs", "insight/crates/insight-engine/src/experience/mod.rs", "insight/crates/insight-engine/src/experience/workflow.rs", "insight/crates/insight-engine/src/experience/episode.rs", "insight/crates/insight-engine/src/experience/observation.rs", "insight/crates/insight-engine/src/experience/attempt.rs", "insight/crates/insight-engine/src/experience/hypothesis.rs", "insight/crates/insight-engine/src/experience/validation.rs", "insight/crates/insight-engine/src/capture.rs", "insight/crates/insight-engine/src/finalize.rs", "insight/crates/insight-engine/src/consolidation.rs", "insight/crates/insight-engine/src/knowledge/mod.rs", "insight/crates/insight-engine/src/knowledge/lesson.rs", "insight/crates/insight-engine/src/knowledge/record.rs", "insight/crates/insight-engine/src/knowledge/relation.rs", "insight/crates/insight-engine/src/knowledge/skill_link.rs", "insight/crates/insight-engine/src/views/mod.rs", "insight/crates/insight-engine/src/views/architecture.rs", "insight/crates/insight-engine/src/views/decisions.rs", "insight/crates/insight-engine/src/views/lessons.rs", "insight/crates/insight-engine/src/views/progress.rs", "insight/crates/insight-engine/src/retrieval/mod.rs", "insight/crates/insight-engine/src/retrieval/reuse_signal.rs"]
validation: ["cargo test -p insight-engine experience"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no MCP layer"]
```
- [ ] T046 [US3] Implement the capture service (tool result → observation/attempt/validation) in `insight/crates/insight-engine/src/capture.rs`

```taskmeta
depends_on: [T045]
write_scope: ["insight/crates/insight-engine/src/capture.rs"]
validation: ["cargo test -p insight-engine capture"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no model-facing tool"]
```
- [ ] T047 [US3] Implement the evidence-gated finalize and the session/task boundary in `insight/crates/insight-engine/src/finalize.rs`

```taskmeta
depends_on: [T044, T045]
write_scope: ["insight/crates/insight-engine/src/finalize.rs"]
validation: ["cargo test -p insight-engine finalize"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no exit-code-only verification"]
```
- [ ] T048 [US3] Implement consolidation (dedupe/stale/lesson proposal) in `insight/crates/insight-engine/src/consolidation.rs` and the daemon daily timer + per-session dedupe key in `rust/crates/forge-cli/src/daemon.rs`

```taskmeta
depends_on: [T045, T044, T038]
write_scope: ["insight/crates/insight-engine/src/consolidation.rs", "rust/crates/forge-cli/src/daemon.rs"]
validation: ["cargo test -p insight-engine consolidation", "cargo test -p forge-cli daemon"]
agent_profile: rust-multi
estimated_minutes: 45
max_attempts: 2
non_goals: ["no blocking foreground work"]
```
- [ ] T049 [US3] Implement the `InsightCaptureSink` port and hooks in `rust/crates/forge-agent/src/`, including a test that the model-facing tool surface is unchanged (FR-050)

```taskmeta
depends_on: [T021, T028]
write_scope: ["rust/crates/forge-agent/src/lib.rs", "rust/crates/forge-agent/src/insight_sink.rs"]
validation: ["cargo test -p forge-agent insight_sink"]
agent_profile: forge-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no insight-api dependency in forge-agent"]
```
- [ ] T050 [US3] Implement the Forge adapter (calls `insight-api`, idempotent) in `rust/crates/forge-api/src/insight_capture.rs`

```taskmeta
depends_on: [T049, T084]
write_scope: ["rust/crates/forge-api/src/lib.rs", "rust/crates/forge-api/src/insight_capture.rs"]
validation: ["cargo test -p forge-api insight_capture"]
agent_profile: forge-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no direct store access"]
```
- [ ] T051 [US3] Implement capture-failure visibility (notice + telemetry) and capture-on-by-default (CD-6) in `rust/crates/forge-cli/src/capture.rs`

```taskmeta
depends_on: [T050]
write_scope: ["rust/crates/forge-cli/src/capture.rs"]
validation: ["cargo test -p forge-cli insight"]
agent_profile: forge-cli
estimated_minutes: 30
max_attempts: 2
non_goals: ["no master switch for capture"]
```












---

## Phase 6: User Story 4 - Contextual recall injected into the agent context (Priority: P2)

**Goal**: Bounded, deterministic recall is resolved before the run loop and injected as an instruction block; disabled by default.

**Independent Test**: Seed verified experience, start a turn, verify the block and budget; disable and verify byte-identical context.

- [ ] T052 [P] [US4] BDD recall scenarios (omit, twice-identical, truncation notice+telemetry, disabled byte-identical) against a scripted insight-api double in `rust/crates/forge-acp/tests/bdd_us4_recall.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-acp/tests/bdd_us4_recall.rs"]
validation: ["cargo test -p forge-acp --test bdd_us4_recall"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T053 [US4] Implement the search/ranking API family in `insight/crates/insight-api/src/search.rs`

```taskmeta
depends_on: [T019, T020]
write_scope: ["insight/crates/insight-api/src/lib.rs", "insight/crates/insight-api/src/search.rs"]
validation: ["cargo test -p insight-api search"]
agent_profile: rust-api
estimated_minutes: 30
max_attempts: 2
non_goals: ["no MCP framing"]
```
- [ ] T054 [US4] Resolve recall asynchronously before `runtime.run().await` via `forge_api::core_exports` in `rust/crates/forge-acp/src/recall.rs`

```taskmeta
depends_on: [T050, T052, T053, T028]
write_scope: ["rust/crates/forge-acp/src/recall.rs"]
validation: ["cargo test -p forge-acp recall"]
agent_profile: forge-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no block_on inside run_inner"]
```
- [ ] T055 [US4] Compose the recall block into `AgentRequest` with the 600-token/2 % budget, deterministic truncation and secret redaction (FR-057) in `rust/crates/forge-acp/src/prompt.rs`

```taskmeta
depends_on: [T054, T031]
write_scope: ["rust/crates/forge-acp/src/prompt.rs"]
validation: ["cargo test -p forge-acp --test bdd_us4_recall"]
agent_profile: forge-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no unbounded injection"]
```
- [ ] T056 [US4] Implement recall-off-by-default and CD-4 in `rust/crates/forge-cli/src/recall.rs`

```taskmeta
depends_on: [T055]
write_scope: ["rust/crates/forge-cli/src/recall.rs"]
validation: ["cargo test -p forge-cli recall"]
agent_profile: forge-cli
estimated_minutes: 30
max_attempts: 2
non_goals: ["no capture switch coupling"]
```
- [ ] T057 [US4] Implement store-unavailable degradation notice in `rust/crates/forge-acp/src/recall.rs`

```taskmeta
depends_on: [T054]
write_scope: ["rust/crates/forge-acp/src/recall.rs"]
validation: ["cargo test -p forge-acp recall_unavailable"]
agent_profile: forge-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no turn failure on recall read"]
```
- [ ] T088 [US4] Implement reuse-signal recording (negative and neutral) for recalled lessons in `insight/crates/insight-engine/src/retrieval/`

```taskmeta
depends_on: [T046]
write_scope: ["insight/crates/insight-engine/src/retrieval/reuse_signal.rs"]
validation: ["cargo test -p insight-engine reuse_signal"]
agent_profile: rust-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no ranking changes", "no MCP layer"]
```
- [ ] T058 [US4] Implement the SC-020 reuse-signal test (negative + neutral) in `insight/crates/insight-engine/tests/bdd_us4_reuse_signal.rs`

```taskmeta
depends_on: [T046, T088]
write_scope: ["insight/crates/insight-engine/tests/bdd_us4_reuse_signal.rs"]
validation: ["cargo test -p insight-engine --test bdd_us4_reuse_signal"]
agent_profile: rust-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```








---

## Phase 7: User Story 5 - Canonical knowledge model and graph (Priority: P2)

**Goal**: Episode/lesson/knowledge records and typed relations are queryable; lessons are evidence-backed; skills stay a linked separate strand.

**Independent Test**: Traverse episode → lesson → decision and episode → lesson → skill in one query surface.

- [ ] T059 [P] [US5] BDD canonical-model scenarios (against the in-memory doubles) in `insight/crates/insight-engine/tests/bdd_us5_canonical_model.rs`

```taskmeta
depends_on: [T021, T014]
write_scope: ["insight/crates/insight-engine/tests/bdd_us5_canonical_model.rs"]
validation: ["cargo test -p insight-engine --test bdd_us5_canonical_model"]
agent_profile: rust-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T060 [P] [US5] SC-018 supersession scenario (against the in-memory doubles) in `insight/crates/insight-engine/tests/bdd_sc018_skill_link_supersession.rs`

```taskmeta
depends_on: [T021, T014]
write_scope: ["insight/crates/insight-engine/tests/bdd_sc018_skill_link_supersession.rs"]
validation: ["cargo test -p insight-engine --test bdd_sc018_skill_link_supersession"]
agent_profile: rust-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T061 [US5] Implement the lesson service (promotion, contested, counterexamples) in `insight/crates/insight-engine/src/knowledge/lesson.rs`

```taskmeta
depends_on: [T059, T060, T045]
write_scope: ["insight/crates/insight-engine/src/knowledge/lesson.rs"]
validation: ["cargo test -p insight-engine lesson"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no skill execution"]
```
- [ ] T062 [US5] Implement typed knowledge records and the full relation set in `insight/crates/insight-engine/src/knowledge/record.rs` and `relation.rs`

```taskmeta
depends_on: [T061]
write_scope: ["insight/crates/insight-engine/src/knowledge/record.rs", "insight/crates/insight-engine/src/knowledge/relation.rs"]
validation: ["cargo test -p insight-engine knowledge"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no untyped edges"]
```
- [ ] T063 [US5] Implement relation traversal queries in `insight/crates/insight-store-surreal/src/knowledge.rs`

```taskmeta
depends_on: [T062, T017]
write_scope: ["insight/crates/insight-store-surreal/src/knowledge.rs"]
validation: ["cargo test -p insight-store-surreal knowledge"]
agent_profile: rust-store
estimated_minutes: 30
max_attempts: 2
non_goals: ["no cross-repo traversal"]
```
- [ ] T064 [US5] Implement the `skill_ref` link (separate lifecycle, supersession-safe) in `insight/crates/insight-engine/src/knowledge/skill_link.rs`

```taskmeta
depends_on: [T061, T060]
write_scope: ["insight/crates/insight-engine/src/knowledge/skill_link.rs"]
validation: ["cargo test -p insight-engine --test bdd_sc018_skill_link_supersession"]
agent_profile: rust-core
estimated_minutes: 30
max_attempts: 2
non_goals: ["no absorption of forge-skills"]
```







---

## Phase 8: User Story 6 - Generated human-readable knowledge views (Priority: P3)

**Goal**: Views are generated from the store, deterministic, and replace manual memory-bank editing after the P6 cutover.

**Independent Test**: Generate twice (byte-identical), change one record (only affected views change), no manual merge.

- [ ] T065 [P] [US6] BDD view-generation scenarios (against the in-memory doubles) in `insight/crates/insight-engine/tests/bdd_us6_views.rs`

```taskmeta
depends_on: [T021]
write_scope: ["insight/crates/insight-engine/tests/bdd_us6_views.rs"]
validation: ["cargo test -p insight-engine --test bdd_us6_views"]
agent_profile: rust-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T066 [P] [US6] BDD Forge export scenarios in `rust/crates/forge-cli/tests/bdd_us6_generated_views.rs`

```taskmeta
depends_on: [T021]
write_scope: ["rust/crates/forge-cli/tests/bdd_us6_generated_views.rs"]
validation: ["cargo test -p forge-cli --test bdd_us6_generated_views"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T067 [US6] Implement the view generator (architecture/decisions/lessons/progress) in `insight/crates/insight-engine/src/views/`

```taskmeta
depends_on: [T065, T062]
write_scope: ["insight/crates/insight-engine/src/views/architecture.rs", "insight/crates/insight-engine/src/views/decisions.rs", "insight/crates/insight-engine/src/views/lessons.rs", "insight/crates/insight-engine/src/views/progress.rs"]
validation: ["cargo test -p insight-engine views"]
agent_profile: rust-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no manual-edit import"]
```
- [ ] T068 [US6] Implement the one-time memory-bank→KnowledgeRecord import, drift check and cutover table (CD-5) in `rust/crates/forge-cli/src/knowledge_import.rs`

```taskmeta
depends_on: [T030, T066, T067]
write_scope: ["rust/crates/forge-cli/src/knowledge_import.rs"]
validation: ["cargo test -p forge-cli knowledge_import"]
agent_profile: forge-cli
estimated_minutes: 45
max_attempts: 2
non_goals: ["no silent overwrite of manual edits"]
```
- [ ] T069 [US6] Document the regeneration workflow in `docs/` and wire `forge export knowledge`

```taskmeta
depends_on: [T067, T068, T084]
write_scope: ["docs/knowledge-runtime.md", "rust/crates/forge-cli/src/export.rs"]
validation: ["cargo test -p forge-cli export"]
agent_profile: docs
estimated_minutes: 30
max_attempts: 2
non_goals: ["no bidirectional sync"]
```






---

## Phase 9: User Story 7 - In-process guidance workflow control (Priority: P3)

**Goal**: Guidance runs in-process with durable phase/gate state; the standalone server remains unchanged.

**Independent Test**: Start a workflow, restart, resume at the last phase; the standalone server still serves other clients.

- [ ] T070 [P] [US7] BDD in-process guidance scenarios (against a scripted ForgeExecutionPort) in `rust/crates/forge-acp/tests/bdd_us7_guidance.rs`

```taskmeta
depends_on: [T021, T032]
write_scope: ["rust/crates/forge-acp/tests/bdd_us7_guidance.rs"]
validation: ["cargo test -p forge-acp --test bdd_us7_guidance"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no implementation changes"]
```
- [ ] T071 [P] [US7] Guidance-state BDD (against a scripted ForgeExecutionPort) in `rust/crates/forge-acp/tests/bdd_us7_guidance_state.rs`

```taskmeta
depends_on: [T070]
write_scope: ["rust/crates/forge-acp/tests/bdd_us7_guidance_state.rs"]
validation: ["cargo test -p forge-acp --test bdd_us7_guidance_state"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no insight-e2e dependency"]
```
- [ ] T072 [US7] Embed `guidance-api` in-process at the composition root in `rust/crates/forge-api/src/guidance.rs`

```taskmeta
depends_on: [T069, T070, T071]
write_scope: ["rust/crates/forge-api/src/lib.rs", "rust/crates/forge-api/src/guidance.rs"]
validation: ["cargo test -p forge-api guidance"]
agent_profile: forge-api
estimated_minutes: 45
max_attempts: 2
non_goals: ["no crate cycle"]
```
- [ ] T073 [US7] Implement the `ForgeExecutionPort` inversion in `rust/crates/forge-api/src/execution_port.rs`

```taskmeta
depends_on: [T072]
write_scope: ["rust/crates/forge-api/src/lib.rs", "rust/crates/forge-api/src/execution_port.rs"]
validation: ["cargo test -p forge-api execution_port"]
agent_profile: forge-api
estimated_minutes: 45
max_attempts: 2
non_goals: ["no guidance→forge crate dependency"]
```
- [ ] T074 [US7] Persist guidance phase/gate state and resume without re-import in `rust/crates/forge-acp/src/guidance_state.rs`

```taskmeta
depends_on: [T072, T073]
write_scope: ["rust/crates/forge-acp/src/guidance_state.rs"]
validation: ["cargo test -p forge-acp --test bdd_us7_guidance_state"]
agent_profile: forge-core
estimated_minutes: 45
max_attempts: 2
non_goals: ["no manual re-import"]
```
- [ ] T075 [US7] Verify standalone guidance-server payload compatibility in `rust/crates/forge-acp/tests/integration_us7_standalone.rs`

```taskmeta
depends_on: [T073, T074]
write_scope: ["rust/crates/forge-acp/tests/integration_us7_standalone.rs"]
validation: ["cargo test -p forge-acp --test integration_us7_standalone"]
agent_profile: forge-test
estimated_minutes: 30
max_attempts: 2
non_goals: ["no standalone schema changes"]
```







---

## Phase 10: Polish & Cross-Cutting Concerns

- [ ] T076 [P] Update `README.md` and the ADR index for the knowledge runtime

```taskmeta
depends_on: [T021]
write_scope: ["README.md", "docs/adr/README.md"]
validation: ["test -s README.md"]
agent_profile: docs
estimated_minutes: 30
max_attempts: 2
non_goals: ["no code changes"]
```
- [ ] T077 [P] Security review: secrets, redaction, loopback bind, token handling, and a secret-free store/log/recall test (FR-057) in both workspaces

```taskmeta
depends_on: [T021]
write_scope: ["insight/crates/insight-evidence/tests/secret_scan.rs", "rust/crates/forge-acp/tests/secret_scan.rs"]
validation: ["grep -R \"api_key\\|token\" docs/ README.md"]
agent_profile: security
estimated_minutes: 45
max_attempts: 2
non_goals: ["no new secrets"]
```
- [ ] T078 [P] Performance baseline: restart <10 s, cross-worktree <5 s, query p95 <1 s at 10k episodes

```taskmeta
depends_on: [T079]
write_scope: ["insight/docs/reference-environment.md"]
validation: ["cargo test --workspace"]
agent_profile: performance
estimated_minutes: 45
max_attempts: 2
non_goals: ["no metric redefinition"]
```
- [ ] T079 Run full gates in both workspaces (`fmt`, `clippy`, `test`, layer, file-size, catalog)

```taskmeta
depends_on: [T022, T040, T051, T058, T064, T069, T075, T086, T089]
write_scope: []
validation: ["cargo fmt --check", "cargo clippy --workspace --all-targets -- -D warnings", "cargo test --workspace", "python insight/scripts/check_layers.py --metadata insight/metadata.json", "python insight/scripts/check_file_size.py --max 500 --changed-only", "python insight/scripts/generate_tool_catalog.py --check"]
agent_profile: rust-workspace
estimated_minutes: 45
max_attempts: 2
non_goals: ["no scope expansion"]
```
- [ ] T080 Update or regenerate the memory bank per the P6 cutover rule

```taskmeta
depends_on: [T079]
write_scope: ["memory-bank/activeContext.md", "memory-bank/progress.md"]
validation: ["git diff --stat memory-bank/"]
agent_profile: docs
estimated_minutes: 30
max_attempts: 2
non_goals: ["no manual edits after cutover"]
```
- [ ] T081 Final independent review and closure (no open HIGH/CRITICAL)

```taskmeta
depends_on: [T079]
write_scope: ["specs/025-forge-knowledge-runtime/tasks.md"]
validation: ["test -s specs/025-forge-knowledge-runtime/tasks.md"]
agent_profile: review
estimated_minutes: 45
max_attempts: 2
non_goals: ["no unclassified HIGH/CRITICAL"]
```







---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** – no dependencies.
- **Foundational (Phase 2)** – depends on Setup; blocks all user stories. The ranking-parity test (T087) is part of this gate.
- **US1 (Phase 3)** and **US2 (Phase 4)** – depend on Foundational; US2 also depends on T018 (identity/alias). US1 owns the SQLite retirement (T089), which runs after the migration (T030) and the golden-fixture verification (T029).
- **US3 (Phase 5)** and **US5 (Phase 7)** – depend on Foundational; they share the engine and should be coordinated (US5 relations depend on US3 entities).
- **US4 (Phase 6)** – depends on Foundational + the search API (T053) and the Forge capture adapter (T050).
- **US6 (Phase 8)** – depends on US5 knowledge records and the Forge CLI.
- **Facade/API/MCP (Phase 2b)** – T083 after the bausteine and the US3–US6 engine/views work; T084 after T053; T085/T086 after T084. Forge-side integration tasks (T050, T054, T069) depend on it.
- **US7 (Phase 9)** – Phase 2 only; depends on Phase 1 completion and the compatibility decisions (T032).
- **Polish (Phase 10)** – depends on all desired stories.

### User Story Dependencies

| Story | Depends on | Independently testable by |
|---|---|---|
| US1 | Foundational | Restart + interrupted + migration scenarios + SQLite retirement (T089) |
| US2 | Foundational, T018 | Worktree A/B + two-repo negative + stale write |
| US3 | Foundational, US5 entities | Tool failure + test run → observation/attempt/validation |
| US4 | Foundational, T050, T053 | Seed experience → recall block → disable → byte-identical |
| US5 | Foundational, US3 entities | Episode → lesson → decision → skill traversal |
| US6 | US5, Forge CLI | Generate twice, change one record, no manual merge |
| Facade/API/MCP | Bausteine, US3–US6 engine + views (T083); T053 (T084); T084 (T085, T086) | API contract tests + frozen 20-tool catalog contract |
| US7 | Phase 1 complete, T032 | Restart + resume + standalone payload |

### Exclusive Resources

| Resource | Owning tasks |
|---|---|
| `insight/Cargo.toml` | T001, T008 |
| `insight/rust-toolchain.toml` | T001, T008 |
| `insight/crates/insight-api/src/lib.rs` | T001, T053, T084 |
| `insight/crates/insight-config/src/lib.rs` | T001, T011 |
| `insight/crates/insight-contracts/src/lib.rs` | T001, T009, T010 |
| `insight/crates/insight-core/src/lib.rs` | T001, T083 |
| `insight/crates/insight-e2e/Cargo.toml` | T001, T006 |
| `insight/crates/insight-e2e/src/lib.rs` | T001, T006 |
| `insight/crates/insight-engine/src/capture.rs` | T045, T046 |
| `insight/crates/insight-engine/src/consolidation.rs` | T045, T048 |
| `insight/crates/insight-engine/src/finalize.rs` | T045, T047 |
| `insight/crates/insight-engine/src/knowledge/lesson.rs` | T045, T061 |
| `insight/crates/insight-engine/src/knowledge/record.rs` | T045, T062 |
| `insight/crates/insight-engine/src/knowledge/relation.rs` | T045, T062 |
| `insight/crates/insight-engine/src/knowledge/skill_link.rs` | T045, T064 |
| `insight/crates/insight-engine/src/lib.rs` | T001, T045 |
| `insight/crates/insight-engine/src/retrieval/reuse_signal.rs` | T045, T088 |
| `insight/crates/insight-engine/src/views/architecture.rs` | T045, T067 |
| `insight/crates/insight-engine/src/views/decisions.rs` | T045, T067 |
| `insight/crates/insight-engine/src/views/lessons.rs` | T045, T067 |
| `insight/crates/insight-engine/src/views/progress.rs` | T045, T067 |
| `insight/crates/insight-engine/tests/bdd_us3_capture.rs` | T041, T043 |
| `insight/crates/insight-evidence/src/lib.rs` | T001, T044 |
| `insight/crates/insight-mcp-server/src/lib.rs` | T001, T085, T086 |
| `insight/crates/insight-mcp-server/src/main.rs` | T001, T085 |
| `insight/crates/insight-ports/src/lib.rs` | T001, T012, T013, T014 |
| `insight/crates/insight-retrieval/src/lib.rs` | T001, T019, T020 |
| `insight/crates/insight-store-surreal/src/identity.rs` | T016, T018 |
| `insight/crates/insight-store-surreal/src/knowledge.rs` | T017, T063 |
| `insight/crates/insight-store-surreal/src/lib.rs` | T001, T015, T016, T017, T018 |
| `insight/docs/reference-environment.md` | T007, T078 |
| `rust/crates/forge-acp/src/prompt.rs` | T031, T055 |
| `rust/crates/forge-acp/src/recall.rs` | T054, T057 |
| `rust/crates/forge-agent/tests/bdd_us3_capture_hooks.rs` | T042, T043 |
| `rust/crates/forge-api/src/composition.rs` | T028, T089 |
| `rust/crates/forge-api/src/lib.rs` | T050, T072, T073 |
| `rust/crates/forge-cli/src/chat.rs` | T028, T089 |
| `rust/crates/forge-cli/src/daemon.rs` | T038, T048 |
| `rust/crates/forge-sessions/src/lib.rs` | T026, T027 |
| `rust/crates/forge-sessions/src/surreal_store.rs` | T027, T037 |

**Module roots not in the table.** `rust/crates/forge-cli/src/main.rs` is a bin-only module root edited by T038, T048, T030, T068, T069, T051 and T056 in that order. The preflight cannot model a module-root registration, so the DAG serialises those tasks through `depends_on` and they never share a wave.

### Parallel Execution Summary

The authoritative parallel grouping is the Wave Map at the top of this file and `generated/execution-waves.md`. Both are produced by the task compiler from `depends_on` and `write_scope`; there is deliberately no second, narrative wave table here.

---

## Parallel Example: User Story 1

```bash
# Write the failing BDD/integration tests together:
Task: "BDD ordered recovery + interrupted turns in rust/crates/forge-sessions/tests/bdd_us1_durable_history.rs"
Task: "BDD mid-turn store loss in rust/crates/forge-acp/tests/bdd_us1_store_loss.rs"
Task: "Recovery classes in rust/crates/forge-sessions/tests/bdd_us1_recovery_classes.rs"
Task: "Migration idempotence in rust/crates/forge-sessions/tests/integration_us1_migration.rs"
```

## Implementation Strategy

### MVP First (US1 + Foundational)

1. Complete Setup (P0) and Foundational (P1–P2).
2. Complete US1 (durable history + migration).
3. **STOP and VALIDATE**: restart, interrupted turn, recovery classes, migration.
4. Deploy/demo the durable journal.

### Incremental Delivery

1. Foundational → US1 (durable history).
2. US2 (repository scope and isolation).
3. US3 + US5 (capture and canonical model) → US4 (recall).
4. US6 (generated views + cutover).
5. US7 (guidance) after Phase 1 is complete.

### Notes

- Tests are mandatory (TDD); write them first and verify they fail.
- Test-first compilation: story tests target port traits and the in-memory doubles (T014) or a scripted port; where an API is not yet implemented, the stub signature lands in Foundational (T012/T013) or the owning port task before the test is considered a valid red.
- **Acceptance tests that run after their implementation** (they assert wiring the implementation task delivers, so they are not red steps): T029, T039, T040, T042, T058, T075. Every other test task is written before the behaviour it covers.
- **Module roots.** `src/lib.rs` / `src/main.rs` / `src/mod.rs` are written by a single owner: `T001` for the insight crates, `T045` pre-declares the whole `insight-engine` module tree, `T026`/`T027` register the Forge journaling ports, `T049`/`T050`/`T072`/`T073`/`T082` register their Forge modules. `rust/crates/forge-cli/src/main.rs` is the one exception (bin-only crate) and is serialised by `depends_on`, see Exclusive Resources.
- Every implementation task carries a `taskmeta` block; `[P]` is derived from dependencies and write scopes, not narrative similarity.
- New `.rs` files stay below 501 LOC; the `--changed-only` gate enforces it on new files.
- Do not modify `Cargo.toml`, `Cargo.lock`, shared registries, schemas or migrations without owning the exclusive resource.
- Commit after each task or logical group; memory bank is updated until P6, then regenerated from the store.
