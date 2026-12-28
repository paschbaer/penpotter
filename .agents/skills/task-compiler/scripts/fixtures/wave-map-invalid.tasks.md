<!--
FROZEN FIXTURE - a marker region plus an invalid plan (unknown dependency).
Expected: exit 2, stderr says the wave map was not written, and the file's bytes
are unchanged.
-->
# Fixture: wave map on an invalid plan

<!-- task-compiler:wave-map:begin -->
<!-- task-compiler:wave-map:end -->

- [ ] T001 First module

```taskmeta
depends_on: ["T999"]
write_scope: ["crates/alpha/src/a.rs"]
```
