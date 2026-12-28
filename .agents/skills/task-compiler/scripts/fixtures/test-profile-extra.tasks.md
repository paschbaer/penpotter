<!--
FROZEN FIXTURE - the profile's final segment is "extra", not "test".
Expected: no warning (this is not classified as a test task).
-->
# Fixture: profile suffix is not test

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

- [ ] T002 Something else

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/demo/tests/foo.rs"]
agent_profile: rust-test-extra
```
