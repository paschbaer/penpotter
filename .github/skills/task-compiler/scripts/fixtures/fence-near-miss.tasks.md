<!--
FROZEN FIXTURE - a fence the opener rule must reject, whose body nevertheless
carries taskmeta keys.
Expected after Phase C: a warning naming the line, AND the task is still
reported as missing metadata (a near miss must not silence the diagnosis).
-->
# Fixture: near-miss fence

- [ ] T001 First module

```yml
depends_on: []
write_scope: ["crates/demo/src/alpha.rs"]
```
