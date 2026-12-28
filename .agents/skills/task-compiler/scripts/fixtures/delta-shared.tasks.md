<!--
FROZEN FIXTURE - two tasks share one file, one is unrelated. Used to prove that
a delta review pulls in write-scope neighbours, and that a REMOVED task's old
neighbours still join the focus set.
-->
# Fixture: delta plan with a shared file

| Wave | Tasks |
|---|---|
| W1 | T001 |
| W2 | T002 |
| W3 | T003 |

| File | Tasks |
|---|---|
| `crates/alpha/src/shared.rs` | T001, T002 |

- [ ] T001 First writer

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/shared.rs"]
```

- [ ] T002 Second writer

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/alpha/src/shared.rs"]
```

- [ ] T003 Unrelated module

```taskmeta
depends_on: []
write_scope: ["crates/beta/src/b.rs"]
```
