<!--
FROZEN FIXTURE - two tasks in ONE parallel segment both imply crates/demo/src/lib.rs.
Expected after Phase B: ERROR (same-segment implied-root clash).
-->
# Fixture: implied root clash, same segment

| Wave | Tasks |
|---|---|
| W1 | T001, T002 |

- [ ] T001 First module

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/alpha.rs"]
```

- [ ] T002 Second module

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/beta.rs"]
```
