<!--
FROZEN FIXTURE - an implied module root with no wave table.
Without waves the conflict check cannot run, so P10 must report itself as not
executed rather than as a pass. Expected after Phase B: '(not executed)'.
-->
# Fixture: implied root without a wave table

- [ ] T001 New module, no plan

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/alpha.rs"]
```
