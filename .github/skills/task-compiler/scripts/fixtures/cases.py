"""Declarative regression cases for the task-compiler.

Pure data: the runner in run_fixtures.py executes them. Kept in its own file so
adding a case never touches runner logic, and so neither file has to absorb the
other's growth.
"""

import re

WAVE_BEGIN = "<!-- task-compiler:wave-map:begin -->"
WAVE_END = "<!-- task-compiler:wave-map:end -->"
WAVE_ROW_SHAPE = re.compile(r"^\| W\d+ \| .+ \|$")


# Declarative cases. Every later RED task appends a row here instead of editing
# runner logic; the expectation vocabulary is deliberately small and explicit.
NEW_CASES = [
    {
        "name": "wave-map-unbalanced",
        "kind": "compile",
        "fixture": "wave-map-unbalanced.tasks.md",
        "args": ["--write-wave-map", "--deterministic"],
        "expect": {"exit_code": 1, "stderr_contains": "marker", "file_unchanged": True},
        "scenario": (
            "Given a plan whose wave-map region is opened and never closed, "
            "when the compiler runs with --write-wave-map, then it exits non-zero "
            "and leaves the file untouched."
        ),
    },
    {
        "name": "wave-map-roundtrip",
        "kind": "compile",
        "fixture": "wave-map-roundtrip.tasks.md",
        "args": ["--write-wave-map", "--deterministic"],
        "expect": {"exit_code": 0, "idempotent": True, "rows_between_markers": True,
                   "line_endings_preserved": True},
        "scenario": (
            "Given a plan with an empty wave-map region, when the compiler runs twice, "
            "then the output is byte-identical and every row matches | W<n> | ids |."
        ),
    },
    {
        "name": "multi-fence-yaml",
        "kind": "compile",
        "fixture": "multi-fence-yaml.tasks.md",
        "expect": {
            "exit_code": 0,
            "report_not_contains": ["T001: missing taskmeta"],
            "json_paths": [("tasks.0.meta.write_scope", ["crates/demo/src/alpha.rs"])],
        },
        "scenario": (
            "Given a task whose metadata sits in a fence opened with 'yaml taskmeta', "
            "when the compiler runs, then the fenced values are used."
        ),
    },
    {
        "name": "fence-near-miss",
        "kind": "compile",
        "fixture": "fence-near-miss.tasks.md",
        "expect": {
            "exit_code": 2,
            "report_contains": ["not parsed", "line 11"],
        },
        "scenario": (
            "Given a rejected fence carrying depends_on:, when the compiler runs, "
            "then a warning names the line and the task is still diagnosed."
        ),
    },
    {
        "name": "unchanged-strict",
        "kind": "compile",
        "fixture": "unchanged-strict.tasks.md",
        "expect": {"exit_code": 0, "report_not_contains": ["not parsed"]},
        "scenario": (
            "Given a plain 'taskmeta' fence, when the compiler runs, then it parses "
            "exactly as before."
        ),
    },
    {
        "name": "wave-row-ew",
        "kind": "preflight",
        "fixture": "wave-row-ew.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given a valid plan whose rows are prefixed EW, when the preflight runs, "
            "then it behaves exactly as with W rows."
        ),
    },
    {
        "name": "wave-row-word",
        "kind": "preflight",
        "fixture": "wave-row-word.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given a valid plan whose rows are prefixed Wave, when the preflight runs, "
            "then it behaves exactly as with W rows."
        ),
    },
    {
        "name": "wave-row-prose",
        "kind": "preflight",
        "fixture": "wave-row-prose.tasks.md",
        "expect": {"errors_contain": ["T002: exists in the task list but is in NO proposed wave"]},
        "scenario": (
            "Given a prose line starting with 'Wave' that names T002, when the preflight "
            "runs, then the prose is not placement and T002 is reported unplaced."
        ),
    },
    {
        "name": "range-wave",
        "kind": "range_agreement",
        "fixture": "range-wave.tasks.md",
        "expect": {},
        "scenario": (
            "Given a wave row declaring T010 to T013 as a range, when both the preflight "
            "parser and an independent expansion read it, then the two id sets are equal."
        ),
    },
    {
        "name": "graph-contract",
        "kind": "compile",
        "fixture": "graph-contract.tasks.md",
        "copy_rel": "specs/demo-feature/tasks.md",
        "args": ["--deterministic"],
        "expect": {
            "exit_code": 0,
            "json_has": ["compiler_version"],
            "json_absent": ["generated_at"],
            "json_paths": [
                ("feature", "demo-feature"),
                ("conflicts", []),
                ("exclusive_resource_conflicts", []),
            ],
            "idempotent": True,
        },
        "scenario": (
            "Given a valid two-task plan under specs/demo-feature, when the compiler runs "
            "with --deterministic, then the contract keys exist, feature is derived and "
            "generated_at is omitted."
        ),
    },
    {
        "name": "graph-contract-timestamp",
        "kind": "compile",
        "fixture": "graph-contract.tasks.md",
        "expect": {"exit_code": 0, "json_has": ["generated_at"]},
        "scenario": (
            "Given the same plan without --deterministic, when the compiler runs, then "
            "generated_at is present."
        ),
    },
    {
        "name": "write-scope-conflict",
        "kind": "compile",
        "fixture": "conflicts.tasks.md",
        "expect": {
            "exit_code": 0,
            "json_paths": [
                ("conflicts.0.kind", "write_scope"),
                ("conflicts.0.resource", "crates/alpha/src/shared.rs"),
                ("conflicts.0.a", "T001"),
                ("conflicts.0.b", "T002"),
                ("conflicts.0.wave_a", 1),
                ("conflicts.0.wave_b", 2),
                ("exclusive_resource_conflicts", []),
            ],
            "json_absent": ["conflicts.1"],
        },
        "scenario": (
            "Given two independent tasks writing one file, when the compiler packs the "
            "waves, then exactly one write_scope conflict records both ids and both waves."
        ),
    },
    {
        "name": "exclusive-resource-conflict",
        "kind": "compile",
        "fixture": "exclusive-conflicts.tasks.md",
        "expect": {
            "exit_code": 0,
            "json_paths": [
                ("conflicts.0.kind", "exclusive_resource"),
                ("conflicts.0.resource", "xtask rules"),
                ("exclusive_resource_conflicts.0.kind", "exclusive_resource"),
            ],
            "json_absent": ["conflicts.1"],
        },
        "scenario": (
            "Given two tasks claiming the same exclusive resource, when the compiler packs "
            "then the deferral is recorded in both conflict arrays."
        ),
    },
    {
        "name": "wave-map-roundtrip-crlf",
        "kind": "compile",
        "fixture": "wave-map-roundtrip.tasks.md",
        "crlf": True,
        "args": ["--write-wave-map", "--deterministic"],
        "expect": {
            "exit_code": 0,
            "idempotent": True,
            "rows_between_markers": True,
            "line_endings_preserved": True,
        },
        "scenario": (
            "Given the same plan with CRLF line endings, when the compiler writes the "
            "wave map, then every byte outside the region is unchanged."
        ),
    },
    {
        "name": "wave-map-invalid-plan",
        "kind": "compile",
        "fixture": "wave-map-invalid.tasks.md",
        "args": ["--write-wave-map", "--deterministic"],
        "expect": {
            "exit_code": 2,
            "stderr_contains": "not written",
            "file_unchanged": True,
        },
        "scenario": (
            "Given a marker region in an invalid plan, when the compiler runs, then it "
            "reports that the map was not written and leaves the file untouched."
        ),
    },
    {
        "name": "fence-near-miss-bare",
        "kind": "compile",
        "fixture": "fence-near-miss-bare.tasks.md",
        "expect": {
            "exit_code": 2,
            "report_contains": ["not parsed", "line 11"],
        },
        "scenario": (
            "Given a BARE fence carrying depends_on:, when the compiler runs, then the "
            "near miss is warned about, not skipped."
        ),
    },
    {
        "name": "dep-range-fenced",
        "kind": "compile",
        "fixture": "dep-range-fenced.tasks.md",
        "expect": {
            "exit_code": 0,
            "json_paths": [("tasks.3.meta.depends_on", ["T001", "T002", "T003"])],
        },
        "scenario": (
            "Given a fenced depends_on declaring T001 to T003, when the compiler runs, "
            "then all three ids are dependencies (no phantom cycle)."
        ),
    },
    {
        "name": "wave-row-padded",
        "kind": "preflight",
        "fixture": "wave-row-padded.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given a wave row padded with extra spaces, when the preflight runs, then it "
            "is still a row."
        ),
    },
    {
        "name": "test-after-impl",
        "kind": "preflight",
        "fixture": "test-after-impl.tasks.md",
        "expect": {
            "errors_count": 0,
            "warnings_count": 1,
            "warnings_contain": ["runs after its implementation", "T001", "T002"],
        },
        "scenario": (
            "Given a test task depending on the task that implements its module, when the "
            "preflight runs, then one warning names both ids and the module."
        ),
    },
    {
        "name": "test-accepted",
        "kind": "preflight",
        "fixture": "test-accepted.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given the same shape with acceptance_test: true, when the preflight runs, "
            "then it stays silent."
        ),
    },
    {
        "name": "test-other-crate",
        "kind": "preflight",
        "fixture": "test-other-crate.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given the same stem in a different crate, when the preflight runs, then it "
            "stays silent."
        ),
    },
    {
        "name": "test-other-stem",
        "kind": "preflight",
        "fixture": "test-other-stem.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given the same crate but another stem, when the preflight runs, then it stays "
            "silent."
        ),
    },
    {
        "name": "no-test-profile",
        "kind": "preflight",
        "fixture": "no-test-profile.tasks.md",
        "expect": {"errors_count": 0, "report_contains": ["P11 — examined=0 (not executed)"]},
        "scenario": (
            "Given a plan with no test profile, when the preflight writes its report, then "
            "P11 is reported as not executed rather than passing silently."
        ),
    },
    {
        "name": "delta-unknown-ref",
        "kind": "delta",
        "fixture": "delta-plan.tasks.md",
        "ref": "no-such-ref-xyz",
        "expect": {"exit_code": 2, "stderr_contains": "unknown revision"},
        "scenario": (
            "Given a git repository and an unknown ref, when --delta is passed, then it "
            "exits 2 and names the ref instead of silently reviewing everything."
        ),
    },
    {
        "name": "delta-no-changes",
        "kind": "delta",
        "fixture": "delta-plan.tasks.md",
        "ref": "HEAD",
        "expect": {"exit_code": 0, "report_contains": ["reviewed 0 of 3"]},
        "scenario": (
            "Given an unmodified plan, when --delta runs against HEAD, then zero tasks "
            "are reviewed and the header says so."
        ),
    },
    {
        "name": "delta-formatting-only",
        "kind": "delta",
        "fixture": "delta-plan.tasks.md",
        "mutate": "whitespace",
        "ref": "HEAD",
        "expect": {"exit_code": 0, "report_contains": ["reviewed 0 of 3"]},
        "scenario": (
            "Given a plan whose only change is whitespace, when --delta runs, then no task "
            "counts as changed (the comparison is parsed, not textual)."
        ),
    },
    {
        "name": "test-uppercase",
        "kind": "preflight",
        "fixture": "test-uppercase.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 1, "warnings_contain": ["(foo)"]},
        "scenario": (
            "Given an uppercase TEST profile, when the preflight runs, then the suffix "
            "match is case-insensitive and the warning fires."
        ),
    },
    {
        "name": "test-profile-extra",
        "kind": "preflight",
        "fixture": "test-profile-extra.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 0},
        "scenario": (
            "Given a profile whose final segment is 'extra', when the preflight runs, "
            "then it is not a test task and stays silent."
        ),
    },
    {
        "name": "test-accepted-false",
        "kind": "preflight",
        "fixture": "test-accepted-false.tasks.md",
        "expect": {"errors_count": 0, "warnings_count": 1},
        "scenario": (
            "Given acceptance_test: false, when the preflight runs, then the warning is "
            "NOT suppressed (only an explicit true suppresses)."
        ),
    },
    {
        "name": "module-identity-units",
        "kind": "units",
        "fixture": "graph-contract.tasks.md",
        "expect": {},
        "scenario": (
            "Given paths, when module_stem and crate_key are asked, then a test file, a "
            "module file and a mod.rs agree while crate roots identify nothing."
        ),
    },
    {
        "name": "delta-ordering-regression",
        "kind": "delta",
        "fixture": "delta-plan.tasks.md",
        "mutate": "replace",
        "replace": [["depends_on: []\nwrite_scope: [\"crates/gamma/src/c.rs\"]",
                      "depends_on: [\"T001\"]\nwrite_scope: [\"crates/gamma/src/c.rs\"]"]],
        "ref": "HEAD",
        "expect": {"exit_code": 1, "report_contains": ["not strictly earlier"]},
        "scenario": (
            "Given a changed task that gains a same-wave dependency, when --delta runs, "
            "then the ordering violation is still reported (a delta run must never turn a "
            "FAIL into a PASS)."
        ),
    },
    {
        "name": "delta-neighbour",
        "kind": "delta",
        "fixture": "delta-shared.tasks.md",
        "mutate": "replace",
        "replace": [["- [ ] T002 Second writer", "- [ ] T002 Second writer, retitled"]],
        "ref": "HEAD",
        "expect": {"exit_code": 0, "report_contains": ["reviewed 2 of 3"]},
        "scenario": (
            "Given one changed task that shares a file with another, when --delta runs, "
            "then the writing neighbour joins the focus set."
        ),
    },
    {
        "name": "delta-removed-task",
        "kind": "delta",
        "fixture": "delta-shared.tasks.md",
        "mutate": "drop_task",
        "drop_task": "T001",
        "ref": "HEAD",
        "expect": {"exit_code": 1, "report_contains": ["1 changed", "reviewed 1 of 2",
                                                       "depends on unknown task T001"]},
        "scenario": (
            "Given a removed task that used to share a file, when --delta runs, then the "
            "removal is counted, the former neighbour is still reviewed, and the now "
            "dangling dependency is reported."
        ),
    },
    {
        "name": "delta-wave-move",
        "kind": "delta",
        "fixture": "delta-plan.tasks.md",
        "mutate": "replace",
        "replace": [["| W1 | T001, T003 |", "| W1 | T001 |"],
                      ["| W2 | T002 |", "| W2 | T003, T002 |"]],
        "ref": "HEAD",
        "expect": {"exit_code": 0, "report_contains": ["reviewed 1 of 3"]},
        "scenario": (
            "Given only the wave placement of a task changed, when --delta runs, then that "
            "task counts as changed."
        ),
    },
]
