<!--
FROZEN FIXTURE - a prose line starting with "Wave" mentions the second task but
is NOT a table row.
Expected after Phase C: T002 is reported as present in the task list but in no
proposed wave; the prose must never be read as placement.
-->
# Fixture: prose that looks like a wave row

| Wave | Tasks |
|---|---|
| W1 | T001 |

Wave 2 will cover T002 once the first module lands.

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
