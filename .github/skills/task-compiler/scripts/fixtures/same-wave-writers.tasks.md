<!--
FROZEN FIXTURE - synthetic plan with two writers of one file in one parallel segment.

Expected in every revision: FAIL. Two independent writes to src/shared.rs must not
run in parallel, and the file is not declared in the exclusive-resources table.
This case exists to prove the Phase A change did not loosen anything.
-->

# Fixture: same-wave writers

| Wave | Tasks |
|---|---|
| W1 | T001, T002 |

| Resource | Owning tasks |
|---|---|
| `src/shared.rs` | T001, T002 |

- [ ] T001 [P] First writer

```taskmeta
depends_on: []
write_scope: ["src/shared.rs"]
```

- [ ] T002 [P] Second writer

```taskmeta
depends_on: []
write_scope: ["src/shared.rs"]
```
