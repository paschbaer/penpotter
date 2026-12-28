<!--
FROZEN FIXTURE - an uppercase TEST profile. The suffix match is case-insensitive.
Expected: one warning.
-->
# Fixture: uppercase test profile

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
agent_profile: TEST
```
