<!--
FROZEN FIXTURE - a plan with no test profile at all.
Expected after Phase D: P11 renders 'examined=0 (not executed)', never a silent pass.
-->
# Fixture: no test profile

| Wave | Tasks |
|---|---|
| W1 | T001, T002 |

- [ ] T001 First module

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
agent_profile: rust-builder
```

- [ ] T002 Second module

```taskmeta
depends_on: []
write_scope: ["crates/beta/src/b.rs"]
agent_profile: rust-builder
```
