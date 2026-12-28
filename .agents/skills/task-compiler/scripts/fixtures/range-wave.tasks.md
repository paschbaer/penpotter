<!--
FROZEN FIXTURE - one wave row declares an id RANGE (T010–T013).
Expected after Phase C: the range expands to the same ids the dependency parser
produces, so all four tasks count as placed and the plan is clean.
-->
# Fixture: id range inside a wave row

| Wave | Tasks |
|---|---|
| W1 | T010–T013 |

- [ ] T010 Module a

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
```

- [ ] T011 Module b

```taskmeta
depends_on: []
write_scope: ["crates/beta/src/b.rs"]
```

- [ ] T012 Module c

```taskmeta
depends_on: []
write_scope: ["crates/gamma/src/c.rs"]
```

- [ ] T013 Module d

```taskmeta
depends_on: []
write_scope: ["crates/delta/src/d.rs"]
```
