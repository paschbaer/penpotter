<!--
FROZEN FIXTURE - synthetic plan with a numeric/execution inversion on one shared file.

insight-api/src/lib.rs is written by T001, T084 and T053.
Execution order:  T001 (W1) -> T084 (W2) -> T053 (W3)
Numeric order:    T001 < T053 < T084

The old ownership check derived its "declared order" from sorted ids, so it
compared [T001, T053, T084] against the compiled [T001, T084, T053] and reported
a hard error on a correct plan. Expected after Phase A: zero errors.
-->

# Fixture: numeric order diverges from execution order

| Wave | Tasks |
|---|---|
| W1 | T001 |
| W2 | T084 |
| W3 | T053 |

| Resource | Owning tasks |
|---|---|
| `insight/crates/insight-api/src/lib.rs` | T001, T053, T084 |

- [ ] T001 Workspace skeleton

```taskmeta
depends_on: []
write_scope: ["insight/crates/insight-api/src/lib.rs"]
```

- [ ] T084 Search family (executes first)

```taskmeta
depends_on: ["T001"]
write_scope: ["insight/crates/insight-api/src/lib.rs"]
```

- [ ] T053 API facade (executes last, sorts before T084)

```taskmeta
depends_on: ["T084"]
write_scope: ["insight/crates/insight-api/src/lib.rs"]
```
