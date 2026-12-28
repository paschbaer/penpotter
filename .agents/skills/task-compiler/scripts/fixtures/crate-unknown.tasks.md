<!--
FROZEN FIXTURE - a validation naming a crate that is neither installed on disk
nor declared by the plan.
Expected after Phase B: WARNING naming no_such_crate_xyz.
-->
# Fixture: unknown crate

| Wave | Tasks |
|---|---|
| W1 | T001 |

- [ ] T001 Validates an unknown crate

```taskmeta
depends_on: []
write_scope: ["docs/notes.md"]
validation: ["cargo test -p no_such_crate_xyz --test whatever"]
```
