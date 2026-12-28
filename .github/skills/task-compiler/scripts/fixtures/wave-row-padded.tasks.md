<!--
FROZEN FIXTURE - the wave table is padded like a formatter would emit it
(extra spaces around the cells).
Expected: parsed like any other W row, so the plan is clean.
-->
# Fixture: padded wave row

| Wave | Tasks |
|---|---|
|  W1  |  T001, T002  |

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
