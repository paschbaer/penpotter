<!--
FROZEN FIXTURE - the test task depends on the very task that implements the
module it covers (same crate, same stem).
Expected after Phase D: one WARNING naming both tasks and the module; exit 0.
-->
# Fixture: test after implementation

| Wave | Tasks |
|---|---|
| W1 | T001 |
| W2 | T002 |

- [ ] T001 Implement module foo

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/foo.rs"]
agent_profile: rust-builder
```

- [ ] T002 Test module foo

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/demo/tests/foo.rs"]
agent_profile: rust-test
```
