<!--
FROZEN FIXTURE - same crate, DIFFERENT stem.
Expected after Phase D: no warning (the test covers another module).
-->
# Fixture: same crate, other stem

| Wave | Tasks |
|---|---|
| W1 | T001 |
| W2 | T002 |

- [ ] T001 Implement module bar

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/bar.rs"]
agent_profile: rust-builder
```

- [ ] T002 Test module foo

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/demo/tests/foo.rs"]
agent_profile: rust-test
```
