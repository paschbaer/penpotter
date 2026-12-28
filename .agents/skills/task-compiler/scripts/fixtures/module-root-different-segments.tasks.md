<!--
FROZEN FIXTURE - the same two modules, but in DIFFERENT segments of one wave.
Expected after Phase B: no finding, proving the implied-root rule is narrowed
to one parallel segment rather than disabled.
-->
# Fixture: implied root clash across segments

| Wave | Tasks |
|---|---|
| W1 | T001 -> T002 |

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
