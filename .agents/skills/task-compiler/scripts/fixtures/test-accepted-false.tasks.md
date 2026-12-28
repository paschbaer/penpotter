<!--
FROZEN FIXTURE - acceptance_test explicitly false must NOT suppress the warning.
Expected: one warning.
-->
# Fixture: acceptance_test false does not suppress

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
acceptance_test: false
```
