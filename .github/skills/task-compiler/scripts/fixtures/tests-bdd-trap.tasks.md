<!--
FROZEN FIXTURE - a declared test path that Cargo never compiles.
crates/demo/tests/bdd/us1.rs is two levels below tests/, so it is not a test
target; the validation names a target that cannot exist.
Expected after Phase B: ERROR (reverse direction of the test-target check).
-->
# Fixture: tests/bdd trap

| Wave | Tasks |
|---|---|
| W1 | T001 |

- [ ] T001 Writes a non-discoverable test path

```taskmeta
depends_on: []
write_scope: ["crates/demo/tests/bdd/us1.rs"]
validation: ["cargo test -p demo --test bdd_us1"]
```
