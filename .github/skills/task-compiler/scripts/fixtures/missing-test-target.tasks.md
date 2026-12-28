<!--
FROZEN FIXTURE - a validation naming a target that exists nowhere.
Neither the plan nor crates/demo (absent from disk) provides it.
Expected after Phase B: WARNING naming ghost_target.
-->
# Fixture: missing test target

| Wave | Tasks |
|---|---|
| W1 | T001 |

- [ ] T001 Validates a target nobody creates

```taskmeta
depends_on: []
write_scope: ["crates/demo/src/lib.rs"]
validation: ["cargo test -p demo --test ghost_target"]
```
