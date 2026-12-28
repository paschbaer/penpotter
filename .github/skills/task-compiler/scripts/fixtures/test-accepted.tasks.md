<!--
FROZEN FIXTURE - the same shape, explicitly accepted as an acceptance test.
Expected after Phase D: no warning at all.
-->
# Fixture: accepted test after implementation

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

- [ ] T002 Acceptance test for module foo

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/demo/tests/foo.rs"]
agent_profile: rust-test
acceptance_test: true
```
