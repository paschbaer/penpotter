<!--
FROZEN FIXTURE - same stem, DIFFERENT crate.
Expected after Phase D: no warning (the modules are not the same module).
-->
# Fixture: same stem, other crate

| Wave | Tasks |
|---|---|
| W1 | T001 |
| W2 | T002 |

- [ ] T001 Implement module foo in alpha

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/foo.rs"]
agent_profile: rust-builder
```

- [ ] T002 Test module foo in beta

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/beta/tests/foo.rs"]
agent_profile: rust-test
```
