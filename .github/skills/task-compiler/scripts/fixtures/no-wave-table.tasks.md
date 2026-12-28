<!--
FROZEN FIXTURE - a plan without a wave table.

Given: tasks exist but no `| W<n> |` rows.
When:  the preflight runs.
Then:  placement (P2) and the graph cross-check (P7) are reported as NOT EXECUTED,
       while P1 still reports a non-zero examined count. This pins the difference
       between "examined 0 items" and "did not run".
-->

# Fixture: no wave table

- [ ] T001 Only task

```taskmeta
depends_on: []
write_scope: ["src/only.rs"]
```
