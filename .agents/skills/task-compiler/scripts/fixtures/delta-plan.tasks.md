<!--
FROZEN FIXTURE - a three-task plan used by the delta harness. Two first-wave
tasks with disjoint scopes, one dependent, and a wave table that matches.
-->
# Fixture: delta plan

| Wave | Tasks |
|---|---|
| W1 | T001, T003 |
| W2 | T002 |

- [ ] T001 Module a

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
```

- [ ] T002 Module b

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/beta/src/b.rs"]
```

- [ ] T003 Module c

```taskmeta
depends_on: []
write_scope: ["crates/gamma/src/c.rs"]
```
