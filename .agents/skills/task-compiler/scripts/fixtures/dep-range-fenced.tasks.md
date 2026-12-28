<!--
FROZEN FIXTURE - a fenced depends_on declaring an id RANGE. The fenced scheme
must expand it exactly like the wave rows do, otherwise T002 is never seen as a
dependency and the report invents a cycle.
Expected: 0 errors, T004 depends on T001, T002 and T003.
-->
# Fixture: dependency range in a fenced block

- [ ] T001 Module a

```taskmeta
depends_on: []
write_scope: ["crates/alpha/src/a.rs"]
```

- [ ] T002 Module b

```taskmeta
depends_on: []
write_scope: ["crates/beta/src/b.rs"]
```

- [ ] T003 Module c

```taskmeta
depends_on: []
write_scope: ["crates/gamma/src/c.rs"]
```

- [ ] T004 Module d

```taskmeta
depends_on: ["T001–T003"]
write_scope: ["crates/delta/src/d.rs"]
```
