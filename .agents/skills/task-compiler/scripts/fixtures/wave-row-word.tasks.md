<!--
FROZEN FIXTURE - the wave table spells the prefix out as "Wave".
Expected after Phase C: parsed exactly like W, so the plan is clean.
-->
# Fixture: word-prefixed wave rows

| Wave | Tasks |
|---|---|
| Wave 1 | T001, T002 |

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
