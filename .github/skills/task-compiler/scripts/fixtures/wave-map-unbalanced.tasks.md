<!--
FROZEN FIXTURE - the wave-map region is opened and never closed.
Expected: a hard error, and no byte of this file may change.
-->
# Fixture: unbalanced wave-map markers

<!-- task-compiler:wave-map:begin -->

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
depends_on: ["T001"]
write_scope: ["crates/demo/src/beta.rs"]
```
