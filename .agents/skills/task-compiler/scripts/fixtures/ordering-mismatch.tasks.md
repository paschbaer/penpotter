<!--
FROZEN FIXTURE - synthetic plan whose declared order contradicts the compiled order.

T001 and T002 both write src/shared.rs; the file is declared as an exclusive
resource, so the only remaining question is sequencing. The runner compiles a
graph that places T002 before T001, which contradicts the declared wave table.

Expected in every revision: FAIL. This case proves the ordering comparison is
still live after Phase A.
-->

# Fixture: declared order contradicts compiled order

| Wave | Tasks |
|---|---|
| W1 | T001 |
| W2 | T002 |

| Resource | Owning tasks |
|---|---|
| `src/shared.rs` | T001, T002 |

- [ ] T001 First writer

```taskmeta
depends_on: []
write_scope: ["src/shared.rs"]
```

- [ ] T002 Second writer

```taskmeta
depends_on: ["T001"]
write_scope: ["src/shared.rs"]
```
