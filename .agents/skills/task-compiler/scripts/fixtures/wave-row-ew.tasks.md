<!--
FROZEN FIXTURE - the wave table uses the EW prefix.
Expected after Phase C: parsed exactly like W, so the plan is clean.
-->
# Fixture: EW-prefixed wave rows

| Wave | Tasks |
|---|---|
| EW1 | T001, T002 |

- [ ] T001 First module

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
```

- [ ] T002 Second module

```taskmeta
depends_on: []
write_scope: ["crates/beta/src/b.rs"]
```
