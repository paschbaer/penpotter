<!--
FROZEN FIXTURE - a BARE fence (no info string) carrying taskmeta keys. This is
the most common way to write a wrong fence, so it must not be skipped.
Expected: a near-miss warning naming line 11, and T001 still reported as missing
metadata.
-->
# Fixture: bare fence near miss

- [ ] T001 First module

```
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
```
