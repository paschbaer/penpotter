<!--
FROZEN FIXTURE - a write scope that is exactly the workspace manifest.
Guards the crate-name derivation against an IndexError on a path without a
directory component. Expected after Phase B: no finding, no crash.
-->
# Fixture: workspace manifest scope

| Wave | Tasks |
|---|---|
| W1 | T001 |

- [ ] T001 Creates the workspace manifest

```taskmeta
depends_on: []
write_scope: ["Cargo.toml"]
```
