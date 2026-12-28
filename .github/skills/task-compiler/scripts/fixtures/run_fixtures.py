#!/usr/bin/env python3
"""Regression runner for preflight_review.py.

Each case is a Given/When/Then scenario against a frozen fixture:
  given a task plan with property P
  when  the preflight runs (with or without a compiled graph)
  then  it reports exactly the findings the case expects

The expectations encode the POST-FIX behaviour. Running this file against the
unmodified preflight therefore fails for the three cases named in
docs/adr/0108-ownership-check-order-independence.md: shared-file-numeric-inversion,
deep-directory-scope and report-examined.

Usage: python .agents/skills/task-compiler/scripts/fixtures/run_fixtures.py
Exit code 0 = every case met its expectation.
"""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
PREFLIGHT = SCRIPTS / "preflight_review.py"
COMPILER = SCRIPTS / "compile_tasks.py"

# The wave-row syntax has exactly one implementation: the preflight's parser.
# The runner used to carry its own copy, which could disagree with the tool it
# was testing. Importing also keeps the import path honest, because the runner
# already invokes the preflight as a subprocess rooted at this directory.
for path in (HERE, SCRIPTS):
    if str(path) not in sys.path:
        sys.path.insert(0, str(path))
import preflight_review  # noqa: E402
import shared_meta  # noqa: E402
from cases import NEW_CASES, WAVE_BEGIN, WAVE_END, WAVE_ROW_SHAPE  # noqa: E402
from delta_harness import delta_case  # noqa: E402


def wave_table(path: Path):
    """Rebuild the compiled-wave input from a fixture's wave rows.

    The row syntax comes from preflight_review.parse_waves so the runner cannot
    disagree with the tool it tests.
    """
    waves = []
    text = path.read_text(encoding="utf-8")
    for _, segments in preflight_review.parse_waves(text):
        ids = [tid for seg in segments for tid in shared_meta.expand_id_range(seg)]
        if ids:
            waves.append(ids)
    return waves


def write_graph(tmp: Path, waves, name: str) -> Path:
    path = tmp / f"{name}-graph.json"
    path.write_text(json.dumps({"waves": waves}), encoding="utf-8")
    return path


def split_report(report: str):
    """Return (error_lines, warning_lines) parsed from the markdown report."""
    errors, warnings, section = [], [], None
    for line in report.splitlines():
        if line.startswith("## Errors"):
            section = "errors"
            continue
        if line.startswith("## Warnings"):
            section = "warnings"
            continue
        if line.startswith("## "):
            section = None
            continue
        if line.startswith("- ") and section:
            text = line[2:].strip()
            if text != "None":
                (errors if section == "errors" else warnings).append(text)
    return errors, warnings


def run_preflight(fixture: Path, graph: Path, tmp: Path):
    out = tmp / (fixture.stem + "-report.md")
    proc = subprocess.run(
        [sys.executable, str(PREFLIGHT), str(fixture), "--graph", str(graph), "--out", str(out)],
        capture_output=True, text=True,
    )
    summary = json.loads(proc.stdout)
    report = out.read_text(encoding="utf-8")
    errors, warnings = split_report(report)
    return summary, report, errors, warnings


def case_numeric_inversion(tmp: Path):
    fixture = HERE / "shared-file-numeric-inversion.tasks.md"
    graph = write_graph(tmp, wave_table(fixture), "inversion")
    summary, _, errors, _ = run_preflight(fixture, graph, tmp)
    return summary["errors"] == 0, f"correct plan with inverted ids yields 0 errors (got {len(errors)})"


def case_025_stays_green(tmp: Path):
    fixture = HERE / "025-knowledge-runtime.tasks.md"
    graph = write_graph(tmp, wave_table(fixture), "025")
    summary, _, errors, warnings = run_preflight(fixture, graph, tmp)
    return (summary["errors"] == 0 and summary["warnings"] == 0,
            f"the frozen 025 plan stays green (errors={len(errors)}, warnings={len(warnings)})")


def case_ordering_mismatch(tmp: Path):
    fixture = HERE / "ordering-mismatch.tasks.md"
    graph = write_graph(tmp, [["T002"], ["T001"]], "reversed")
    _, _, errors, _ = run_preflight(fixture, graph, tmp)
    return any("src/shared.rs" in e for e in errors), "compiled order contradicting the declared order is rejected"


def case_same_wave(tmp: Path):
    fixture = HERE / "same-wave-writers.tasks.md"
    graph = write_graph(tmp, wave_table(fixture), "samewave")
    _, _, errors, _ = run_preflight(fixture, graph, tmp)
    return any("run in parallel" in e for e in errors), "two writers in one parallel segment are rejected"


def case_deep_directory(tmp: Path):
    fixture = HERE / "deep-directory-scope.tasks.md"
    graph = write_graph(tmp, wave_table(fixture), "deepdir")
    _, _, errors, _ = run_preflight(fixture, graph, tmp)
    return any("views/" in e for e in errors), "a deeply nested directory scope is rejected"


def case_report_examined(tmp: Path):
    fixture = HERE / "025-knowledge-runtime.tasks.md"
    graph = write_graph(tmp, wave_table(fixture), "025report")
    _, report, _, _ = run_preflight(fixture, graph, tmp)
    return "examined=" in report, "the report states an examined count per executed check"


def case_skipped_is_not_passing(tmp: Path):
    fixture = HERE / "no-wave-table.tasks.md"
    graph = write_graph(tmp, [], "empty")
    _, report, _, _ = run_preflight(fixture, graph, tmp)
    has_p1 = "P1 — examined=1," in report
    marks_skipped = "P2 — examined=0 (not executed)" in report
    return has_p1 and marks_skipped, "a skipped check is reported as not executed, never as passing"


def _run_simple(name: str, tmp: Path):
    fixture = HERE / f"{name}.tasks.md"
    graph = write_graph(tmp, wave_table(fixture), name)
    summary, _, errors, warnings = run_preflight(fixture, graph, tmp)
    return summary, errors, warnings


def case_tests_bdd_trap(tmp: Path):
    _, errors, _ = _run_simple("tests-bdd-trap", tmp)
    return any("tests/bdd/us1.rs" in e for e in errors), "a non-discoverable test path is an error"


def case_missing_target_warns(tmp: Path):
    _, _, warnings = _run_simple("missing-test-target", tmp)
    return any("ghost_target" in w for w in warnings), "a target absent everywhere is a warning naming it"


def case_existing_target_silent(tmp: Path):
    summary, errors, warnings = _run_simple("existing-test-target", tmp)
    ok = summary["errors"] == 0 and not any("golden_fixture" in w for w in warnings)
    return ok, "a target that exists on disk stays silent"


def case_crate_unknown(tmp: Path):
    _, _, warnings = _run_simple("crate-unknown", tmp)
    return any("no_such_crate_xyz" in w for w in warnings), "an unresolvable crate is a warning naming it"


def case_root_same_segment(tmp: Path):
    _, errors, _ = _run_simple("module-root-same-segment", tmp)
    return any("src" in e and ("T001" in e and "T002" in e) for e in errors), (
        "two tasks in one segment implying the same module root is an error"
    )


def case_root_different_segments(tmp: Path):
    summary, errors, _ = _run_simple("module-root-different-segments", tmp)
    return summary["errors"] == 0, "the implied-root rule is silent across segments"


def case_root_manifest_scope(tmp: Path):
    summary, errors, _ = _run_simple("root-manifest-scope", tmp)
    return summary["errors"] == 0 and not errors, "a bare Cargo.toml scope neither crashes nor errors"


def case_root_existing_crate(tmp: Path):
    _, errors, _ = _run_simple("module-root-existing-crate", tmp)
    return any("T001" in e and "T002" in e for e in errors), (
        "new modules under an existing crate still clash when nobody declares its root"
    )


def case_root_no_waves(tmp: Path):
    fixture = HERE / "module-root-no-waves.tasks.md"
    graph = write_graph(tmp, [], "nowaves")
    _, report, _, _ = run_preflight(fixture, graph, tmp)
    return "P10 — examined=0 (not executed)" in report, (
        "P10 reports itself as not executed without a wave table"
    )


CASES = [
    ("shared-file-numeric-inversion", case_numeric_inversion,
     "Given a plan whose shared file is written by T001, T084 and T053 with T084 before T053, "
     "when the preflight runs, then it reports no error."),
    ("025-plan-stays-green", case_025_stays_green,
     "Given the frozen 89-task plan, when the preflight runs, then it reports nothing."),
    ("ordering-mismatch", case_ordering_mismatch,
     "Given a declared order that contradicts the compiled order, when the preflight runs, "
     "then it reports src/shared.rs."),
    ("same-wave-writers", case_same_wave,
     "Given two writers of one file in one parallel segment, when the preflight runs, "
     "then it reports src/shared.rs."),
    ("deep-directory-scope", case_deep_directory,
     "Given a scope ending in insight/crates/insight-engine/src/views/, when the preflight runs, "
     "then it reports it as a directory."),
    ("report-examined", case_report_examined,
     "Given any plan, when the preflight writes its report, then every executed check carries "
     "an examined= count."),
    ("skipped-is-not-passing", case_skipped_is_not_passing,
     "Given a plan without a wave table, when the preflight writes its report, then placement is "
     "reported as not executed while P1 still reports examined=1."),
    ("tests-bdd-trap", case_tests_bdd_trap,
     "Given a declared path crates/demo/tests/bdd/us1.rs, when the preflight runs, then it reports "
     "that the path is not a Cargo test target."),
    ("missing-test-target-warns", case_missing_target_warns,
     "Given a validation naming ghost_target that exists nowhere, when the preflight runs, then it "
     "warns and names the target."),
    ("existing-target-silent", case_existing_target_silent,
     "Given a validation naming an on-disk target the plan does not create, when the preflight runs, "
     "then it stays silent."),
    ("crate-unknown", case_crate_unknown,
     "Given a validation using -p no_such_crate_xyz, when the preflight runs, then it warns and names "
     "the crate."),
    ("module-root-same-segment", case_root_same_segment,
     "Given two tasks in one parallel segment writing src/alpha.rs and src/beta.rs, when the "
     "preflight runs, then it reports the implied module-root clash."),
    ("module-root-different-segments", case_root_different_segments,
     "Given the same two modules in different segments, when the preflight runs, then it stays silent."),
    ("root-manifest-scope", case_root_manifest_scope,
     "Given a write scope of exactly Cargo.toml, when the preflight runs, then it neither crashes nor errors."),
    ("module-root-existing-crate", case_root_existing_crate,
     "Given two new modules under a crate whose lib.rs nobody declares, when the preflight runs, then it reports both tasks."),
    ("module-root-no-waves", case_root_no_waves,
     "Given an implied root and no wave table, when the preflight runs, then P10 reports not executed."),
]




def region(text: str):
    """Return the text between the first begin/end marker pair, or None."""
    if text.count(WAVE_BEGIN) != 1 or text.count(WAVE_END) != 1:
        return None
    start = text.index(WAVE_BEGIN) + len(WAVE_BEGIN)
    end = text.index(WAVE_END)
    return text[start:end] if start <= end else None


def outside_region(data: bytes) -> bytes:
    """Everything except the marker region, as raw bytes.

    Comparing bytes (not decoded text) is what makes a line-ending regression
    visible: universal-newline decoding would hide it.
    """
    begin, end = WAVE_BEGIN.encode(), WAVE_END.encode()
    b, e = data.find(begin), data.find(end)
    return data if b < 0 or e < 0 else data[:b + len(begin)] + data[e:]


def run_compile(fixture: Path, out: Path, args):
    return subprocess.run(
        [sys.executable, str(COMPILER), str(fixture), "--out-dir", str(out), *args],
        capture_output=True, text=True,
    )


def dig(obj, path):
    """Read a dotted path ('tasks.0.meta.write_scope') from parsed JSON."""
    cur = obj
    for part in path.split('.'):
        cur = cur[int(part)] if part.isdigit() else cur[part]
    return cur


def check_region(work: Path, out: Path):
    """The region must hold exactly the compiled waves, one W row each."""
    failures = []
    body = region(work.read_text(encoding="utf-8"))
    if body is None:
        return ["no single marker pair in the output"]
    graph_path = out / "task-graph.json"
    graph = json.loads(graph_path.read_text(encoding="utf-8")) if graph_path.exists() else {}
    expected = [f"| W{i} | {', '.join(wave)} |" for i, wave in enumerate(graph.get("waves", []), 1)]
    rows = [line for line in body.splitlines() if re.match(r"^\| W\d+ ", line)]
    if not rows:
        failures.append("the region stayed empty")
    elif rows != expected:
        failures.append(f"region rows {rows[:2]} != compiled waves {expected[:2]}")
    bad = [row for row in rows if not WAVE_ROW_SHAPE.match(row)]
    if bad:
        failures.append(f"malformed row(s): {bad[:2]}")
    return failures


def check_json(out: Path, expect):
    """Assert the promised task-graph.json contract."""
    failures = []
    graph_path = out / "task-graph.json"
    graph = json.loads(graph_path.read_text(encoding="utf-8")) if graph_path.exists() else {}
    for path in expect.get("json_has", []):
        try:
            dig(graph, path)
        except (KeyError, IndexError, TypeError):
            failures.append(f"{path} is absent from task-graph.json")
    for path in expect.get("json_absent", []):
        try:
            got = dig(graph, path)
        except (KeyError, IndexError, TypeError):
            continue
        failures.append(f"{path} is present ({got!r}) but had to be absent")
    for path, want in expect.get("json_paths", []):
        try:
            got = dig(graph, path)
        except (KeyError, IndexError, TypeError):
            failures.append(f"{path} is absent from task-graph.json")
            continue
        if got != want:
            failures.append(f"{path} = {got!r}, expected {want!r}")
    return failures


def compile_case(case, tmp: Path):
    """Run one declarative compile case against a private copy of its fixture.

    The copy matters: --write-wave-map mutates its input, and a tracked fixture
    must never be rewritten by a test run.
    """
    source = HERE / case["fixture"]
    rel = case.get("copy_rel")
    work = (tmp / rel) if rel else (tmp / (case["name"] + ".tasks.md"))
    work.parent.mkdir(parents=True, exist_ok=True)
    data = source.read_bytes()
    if case.get("crlf"):
        data = data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    work.write_bytes(data)
    original = work.read_bytes()
    out = tmp / (case["name"] + "-out")
    out.mkdir(parents=True, exist_ok=True)
    args = case.get("args", [])
    expect = case["expect"]

    proc = run_compile(work, out, args)
    failures = []

    if "exit_code" in expect and proc.returncode != expect["exit_code"]:
        failures.append(f"exit {proc.returncode} != {expect['exit_code']}: {proc.stderr.strip()[:200]}")
    if expect.get("nonzero_exit") and proc.returncode == 0:
        failures.append("expected a non-zero exit, got 0")
    if "stderr_contains" in expect and expect["stderr_contains"] not in (proc.stderr or ""):
        failures.append(
            f"stderr does not mention {expect['stderr_contains']!r}: {(proc.stderr or '').strip()[:160]}"
        )
    if expect.get("file_unchanged") and work.read_bytes() != original:
        failures.append("the fixture was modified although the run had to abort")

    if expect.get("rows_between_markers"):
        failures.extend(check_region(work, out))

    if expect.get("line_endings_preserved") and outside_region(work.read_bytes()) != outside_region(original):
        failures.append("bytes outside the marker region changed (line endings or content)")

    if expect.get("idempotent"):
        after_first = work.read_bytes()
        run_compile(work, out, args)
        if work.read_bytes() != after_first:
            failures.append("a second run changed the file")

    report_path = out / "validation-report.md"
    report = report_path.read_text(encoding="utf-8") if report_path.exists() else ""
    for needle in expect.get("report_contains", []):
        if needle not in report:
            failures.append(f"report does not contain {needle!r}")
    for needle in expect.get("report_not_contains", []):
        if needle in report:
            failures.append(f"report unexpectedly contains {needle!r}")

    if expect.get("json_paths") or expect.get("json_has") or expect.get("json_absent"):
        failures.extend(check_json(out, expect))

    return (not failures), ("; ".join(failures) if failures else "expectation met")


def preflight_case(case, tmp: Path):
    """Run one declarative preflight case against a frozen fixture."""
    fixture = HERE / case["fixture"]
    graph = write_graph(tmp, wave_table(fixture), case["name"])
    summary, report, errors, warnings = run_preflight(fixture, graph, tmp)
    expect = case["expect"]
    failures = []
    if "errors_count" in expect and len(errors) != expect["errors_count"]:
        failures.append(f"{len(errors)} errors, expected {expect['errors_count']}: {errors[:2]}")
    if "warnings_count" in expect and len(warnings) != expect["warnings_count"]:
        failures.append(f"{len(warnings)} warnings, expected {expect['warnings_count']}: {warnings[:2]}")
    for needle in expect.get("errors_contain", []):
        if not any(needle in e for e in errors):
            failures.append(f"no error mentions {needle!r}")
    for needle in expect.get("warnings_contain", []):
        if not any(needle in w for w in warnings):
            failures.append(f"no warning mentions {needle!r}")
    for needle in expect.get("report_contains", []):
        if needle not in report:
            failures.append(f"report does not contain {needle!r}")
    return (not failures), ("; ".join(failures) if failures else "expectation met")


def range_case(case, tmp: Path):
    """Assert the preflight's parsed ids equal an independently assembled set.

    Scope note: both paths use shared_meta, so this validates the WIRING (that
    parse_waves feeds the range tokens to the shared rule and keeps only task
    ids) rather than the rule itself. The rule is exercised by the compiler's
    dependency-range case.
    """
    fixture = HERE / case["fixture"]
    text = fixture.read_text(encoding="utf-8")
    parsed = sorted(
        tid
        for _, segments in preflight_review.parse_waves(text)
        for segment in segments
        for tid in segment
    )
    independent = set()
    for line in text.splitlines():
        if not re.match(r"^\| (?:W|EW|Wave)\s?\d+ \|", line):
            continue
        body = line.split("|")[2]
        for token in re.split(r'[,\s{}"]+', body):
            independent.update(t for t in shared_meta.expand_id_range([token]) if t)
    if parsed != sorted(independent):
        return False, f"parsed {parsed} != independent {sorted(independent)}"
    return True, f"both paths yield {parsed}"


def units_case(case, tmp: Path):
    """Direct assertions on the path-inference helpers."""
    from rust_paths import crate_key, module_stem
    cases = [
        (module_stem("crates/demo/tests/foo.rs"), "foo"),
        (module_stem("crates/demo/tests/foo/main.rs"), "foo"),
        (module_stem("crates/demo/src/foo.rs"), "foo"),
        (module_stem("crates/demo/src/foo/mod.rs"), "foo"),
        (module_stem("crates/demo/src/lib.rs"), None),
        (module_stem("crates/demo/src/main.rs"), None),
        (module_stem("docs/readme.md"), None),
        (crate_key("crates/demo/src/foo.rs"), "demo"),
        (crate_key("crates/demo/tests/foo.rs"), "demo"),
        (crate_key("src/foo.rs"), "."),
        (crate_key("tests/foo.rs"), "."),
        (crate_key("run_operation/src/foo.rs"), "run_operation"),
    ]
    bad = [(got, want) for got, want in cases if got != want]
    if bad:
        return False, f"mismatches: {bad[:3]}"
    return True, f"{len(cases)} path facts hold"


def run_case(case, tmp: Path):
    kind = case.get("kind", "compile")
    if kind == "preflight":
        return preflight_case(case, tmp)
    if kind == "range_agreement":
        return range_case(case, tmp)
    if kind == "delta":
        return delta_case(case, tmp)
    if kind == "units":
        return units_case(case, tmp)
    return compile_case(case, tmp)


def main():
    if not PREFLIGHT.exists():
        print(f"error: {PREFLIGHT} not found", file=sys.stderr)
        return 2
    failures = 0
    total = len(CASES) + len(NEW_CASES)
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        for name, fn, scenario in CASES:
            ok, detail = fn(tmp)
            print(f"{'PASS' if ok else 'FAIL'}  {name}: {detail}")
            if not ok:
                failures += 1
                print(f"      scenario: {scenario}")
        for case in NEW_CASES:
            ok, detail = run_case(case, tmp)
            print(f"{'PASS' if ok else 'FAIL'}  {case['name']}: {detail}")
            if not ok:
                failures += 1
                print(f"      scenario: {case['scenario']}")
    print()
    print(f"{total - failures}/{total} cases met their expectation.")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
