<!--
FROZEN FIXTURE - metadata lives in a fence opened with "yaml taskmeta".
Expected after Phase C: parsed as fenced metadata, so T001 keeps the declared
write scope instead of falling back to the empty default.
-->
# Fixture: yaml-tagged taskmeta fence

- [ ] T001 First module

```yaml taskmeta
depends_on: []
write_scope: ["crates/demo/src/alpha.rs"]
```

- [ ] T002 Second module

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/demo/src/beta.rs"]
```
