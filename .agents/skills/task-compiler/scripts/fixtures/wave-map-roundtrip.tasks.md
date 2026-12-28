<!--
FROZEN FIXTURE - an empty wave-map region that the compiler must fill.
Expected: exit 0, one row per wave inside the markers, and a byte-identical
second run.
-->
# Fixture: wave-map round trip

<!-- task-compiler:wave-map:begin -->
<!-- task-compiler:wave-map:end -->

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

- [ ] T003 Third module

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/gamma.rs"]
```
