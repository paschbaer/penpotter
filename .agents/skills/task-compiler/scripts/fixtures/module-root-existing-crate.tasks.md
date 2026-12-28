<!--
FROZEN FIXTURE - two NEW modules under an existing crate whose lib.rs nobody declares.
rust/crates/forge-agent/src/lib.rs exists, but neither probe file does, so both
tasks must add a mod line. Expected after Phase B: ERROR.
-->
# Fixture: new modules under an existing crate

| Wave | Tasks |
|---|---|
| W1 | T001, T002 |

- [ ] T001 New module A

```taskmeta
depends_on: []
write_scope: ["rust/crates/forge-agent/src/probe_a.rs"]
```

- [ ] T002 New module B

```taskmeta
depends_on: []
write_scope: ["rust/crates/forge-agent/src/probe_b.rs"]
```
