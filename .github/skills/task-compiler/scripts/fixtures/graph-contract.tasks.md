<!--
FROZEN FIXTURE - a valid two-task plan, used to assert the task-graph.json
contract (feature, compiler_version, generated_at, conflicts arrays).
-->
# Fixture: graph contract

- [ ] T001 First module

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
```

- [ ] T002 Second module

```taskmeta
depends_on: ["T001"]
write_scope: ["crates/beta/src/b.rs"]
```
