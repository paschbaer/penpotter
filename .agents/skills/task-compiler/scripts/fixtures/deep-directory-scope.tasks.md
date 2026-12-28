<!--
FROZEN FIXTURE - synthetic plan for the depth-independent directory-scope check.

Before the fix: `path.count('/') <= 3` exempts this scope, so the preflight is
silent. After the fix: the scope is a directory and must be an error.
-->

# Fixture: deeply nested directory write scope

| Wave | Tasks |
|---|---|
| W1 | T001 |

- [ ] T001 Deep directory scope

```taskmeta
depends_on: []
write_scope: ["insight/crates/insight-engine/src/views/"]
```
