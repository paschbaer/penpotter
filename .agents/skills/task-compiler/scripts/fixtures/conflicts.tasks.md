<!--
FROZEN FIXTURE - two independent tasks writing the SAME file. The packer must
defer one of them and record that deferral as a write-scope conflict.
-->
# Fixture: write-scope conflict

- [ ] T001 First writer

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/shared.rs"]
```

- [ ] T002 Second writer

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/shared.rs"]
```
