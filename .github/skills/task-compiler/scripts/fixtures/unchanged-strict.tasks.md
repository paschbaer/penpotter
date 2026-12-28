<!--
FROZEN FIXTURE - the plain "taskmeta" fence must keep parsing exactly as before.
Expected: exit 0, no warnings.
-->
# Fixture: plain taskmeta fence unchanged

- [ ] T001 First module

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/alpha.rs"]
```
