<!--
FROZEN FIXTURE - the validated target exists on disk, so the forward check must
stay silent even though the plan declares no such file.
rust/crates/forge-acp/tests/golden_fixture.rs is the target.
Expected after Phase B: no finding.
-->
# Fixture: existing test target

| Wave | Tasks |
|---|---|
| W1 | T001 |

- [ ] T001 Runs an existing repository test

```taskmeta
depends_on: []
write_scope: ["docs/notes.md"]
validation: ["cargo test -p forge-acp --test golden_fixture"]
```
