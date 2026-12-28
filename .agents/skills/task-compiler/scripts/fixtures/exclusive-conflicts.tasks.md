<!--
FROZEN FIXTURE - two independent tasks claiming the SAME exclusive resource with
disjoint write scopes. The deferral must be recorded as an exclusive-resource
conflict specifically, not as a write-scope one.
-->
# Fixture: exclusive-resource conflict

- [ ] T001 First claimant

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
exclusive_resources: [xtask rules]
```

- [ ] T002 Second claimant

```taskmeta
depends_on: []
write_scope: ["crates/beta/src/b.rs"]
exclusive_resources: [xtask rules]
```
