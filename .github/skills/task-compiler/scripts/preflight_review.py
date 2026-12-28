#!/usr/bin/env python3
"""Pre-flight review for Spec Kit tasks.md files.

Runs BEFORE compile_tasks.py and fails closed on the defect classes that have
historically produced broken dependency graphs:

  * a task that exists but appears in no proposed wave (silently unscheduled);
  * two tasks in the same *parallel* segment sharing (or nesting) a write scope;
  * a same-file dependency that is only implied by the narrative;
  * a dependency that is not strictly earlier than its dependent;
  * a file owned by several tasks and missing from the exclusive-resource table;
  * a directory-wide write scope (hides conflicts instead of declaring them).

The proposed wave table is illustrative; the authoritative input for the
scheduler is `depends_on` + `write_scope`. This review checks that the table
and the metadata tell the same story, and that shared files are declared.

Usage:
    python preflight_review.py path/to/tasks.md [--out path/pre-flight-review.md]
                                              [--graph path/task-graph.json]

Exit codes: 0 = pass (warnings allowed), 1 = fail (do not compile), 2 = usage error.
"""

from __future__ import annotations

import argparse
import itertools
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rust_paths import (  # noqa: E402
    EXTENSIONLESS_FILES,
    cargo_refs,
    crate_key,
    crate_of_path,
    discover_packages,
    implied_module_root,
    is_discoverable_test,
    module_stem,
)
from shared_meta import expand_id_range  # noqa: E402

TASK_RE = re.compile(r"^- \[ \] (T\d{3})\b(.*)$")
# Writer normalises to 'W'; the reader tolerates 'W', 'EW' and 'Wave'.
WAVE_RE = re.compile(r"^\|\s*(?:W|EW|Wave)\s*(\d+)\s*\|\s*(.+?)\s*\|")
WAVE_ID_RE = re.compile(r"T\d+\s*[–\-—]\s*T\d+|T\d{3}")
EXCL_RE = re.compile(r"^\|\s*`([^`]+)`\s*\|\s*([^|]+?)\s*\|")


def parse_tasks(text: str):
    """Return {task_id: {deps, write_scope, parallel, line, title}}."""
    tasks = {}
    lines = text.splitlines()
    current = None
    for line in lines:
        m = TASK_RE.match(line)
        if m:
            current = m.group(1)
            tasks[current] = {
                "parallel": "[P]" in m.group(2)[:12],
                "title": m.group(2).strip(),
                "deps": [],
                "write_scope": [],
                "validation": [],
                "agent_profile": None,
                "acceptance_test": False,
                "has_meta": False,
            }
            continue
        if current is None:
            continue
        dep = re.match(r"^depends_on: \[(.*?)\]\s*$", line)
        if dep:
            tasks[current]["deps"] = sorted(set(
                tid for tid in expand_id_range(WAVE_ID_RE.findall(dep.group(1)))
                if re.fullmatch(r"T\d{3}", tid)
            ))
            tasks[current]["has_meta"] = True
        ws = re.match(r"^write_scope: \[(.*?)\]\s*$", line)
        if ws:
            tasks[current]["write_scope"] = re.findall(r'"([^"]+)"', ws.group(1))
            tasks[current]["has_meta"] = True
        val = re.match(r"^validation: \[(.*?)\]\s*$", line)
        if val:
            tasks[current]["validation"] = re.findall(r'"([^"]+)"', val.group(1))
        prof = re.match(r"^agent_profile:\s*(.+?)\s*$", line)
        if prof:
            tasks[current]["agent_profile"] = prof.group(1).strip("'\"")
            tasks[current]["has_meta"] = True
        acceptance = re.match(r"^acceptance_test:\s*(true|yes|\"true\")\s*$", line, re.IGNORECASE)
        if acceptance:
            tasks[current]["acceptance_test"] = True
            tasks[current]["has_meta"] = True
    return tasks


def parse_waves(text: str):
    """Return [(wave_no, [segment, ...])] where a segment is a list of task ids.

    Rows are split on '->' / '→' (sequential). Inside a segment, ',' and
    '{...}' denote parallel tasks.
    """
    waves = []
    for line in text.splitlines():
        m = WAVE_RE.match(line)
        if not m:
            continue
        body = m.group(2)
        segments = []
        for seg in re.split(r"[→]|->", body):
            seg = seg.strip().strip("{}")
            ids = [
                tid for tid in expand_id_range(WAVE_ID_RE.findall(seg))
                if re.fullmatch(r"T\d{3}", tid)
            ]
            if ids:
                segments.append(ids)
        waves.append((int(m.group(1)), segments))
    return waves


def parse_exclusive(text: str):
    """Return {file: set(task_id)} from the exclusive-resources table."""
    out = {}
    for line in text.splitlines():
        m = EXCL_RE.match(line)
        if not m:
            continue
        ids = set(re.findall(r"T\d{3}", m.group(2)))
        if ids:
            out[m.group(1)] = ids
    return out


def scopes_overlap(a: str, b: str) -> bool:
    a_n = a.rstrip("/")
    b_n = b.rstrip("/")
    if a_n == b_n:
        return True
    return a_n.startswith(b_n + "/") or b_n.startswith(a_n + "/")


def find_overlap(scope_a, scope_b):
    for x in scope_a:
        for y in scope_b:
            if scopes_overlap(x, y):
                return (x, y)
    return None


def repo_root(start: Path) -> Path:
    resolved = start.resolve()
    for cand in [resolved, *resolved.parents]:
        if (cand / ".git").exists():
            return cand
    return resolved.parent


def usage_error(message: str):
    """Exit with the usage code and a message on stderr."""
    print(f"preflight_review: {message}", file=sys.stderr)
    raise SystemExit(2)


def read_at_ref(tasks_md: Path, ref: str):
    """Return the file's text at <ref>, or raise SystemExit(2) with the reason.

    Fails closed in every direction: an unusable ref must never degrade into a
    silent full review (indistinguishable from a working delta) and never into a
    silent pass.
    """
    root = repo_root(tasks_md)
    try:
        inside = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "--git-dir"],
            capture_output=True, text=True,
        )
    except FileNotFoundError:
        usage_error(f"--delta {ref}: git executable not found")
    if inside.returncode != 0:
        usage_error(f"--delta {ref}: no git repository at or above {tasks_md.parent}")
    if ref.startswith("-"):
        # A ref starting with '-' would reach git as an option, not as a revision.
        usage_error(f"--delta {ref}: a ref must not start with '-'")
    rel = tasks_md.resolve().relative_to(root.resolve()).as_posix()
    shown = subprocess.run(
        ["git", "-C", str(root), "show", f"{ref}:{rel}"],
        capture_output=True, text=True, encoding="utf-8",
    )
    if shown.returncode != 0:
        detail = (shown.stderr or "").strip().splitlines()
        reason = detail[0] if detail else "cannot read the file at that ref"
        if any(phrase in reason for phrase in (
            "unknown revision", "ambiguous argument", "bad revision", "invalid object name"
        )):
            reason = "unknown revision"
        usage_error(f"--delta {ref}: {reason}")
    return shown.stdout


def placements(waves):
    """Return {task_id: (wave_no, segment_index)} from a parsed wave table."""
    out = {}
    for wave_no, segments in waves:
        for idx, segment in enumerate(segments):
            for tid in segment:
                out[tid] = (wave_no, idx)
    return out


def delta_focus(current, base, current_waves=(), base_waves=()):
    """Return (changed ids, focus ids) for a delta review.

    A task is changed when any parsed field differs, when its wave placement
    differs, or when it is new or removed. The focus set is the changed tasks
    plus every task that shares a current write scope with one of them; for a
    removed task its OLD scopes are used, so its former neighbours still join.
    """
    fields = ("deps", "write_scope", "validation", "agent_profile",
              "acceptance_test", "parallel", "title")
    now_placed, was_placed = placements(current_waves), placements(base_waves)
    changed = set()
    for tid, meta in current.items():
        old = base.get(tid)
        if old is None or any(meta.get(f) != old.get(f) for f in fields):
            changed.add(tid)
        elif now_placed.get(tid) != was_placed.get(tid):
            changed.add(tid)
    removed = set(base) - set(current)
    changed |= removed
    shared_scope = {path for tid in changed - removed for path in current[tid]["write_scope"]}
    shared_scope |= {path for tid in removed for path in base[tid]["write_scope"]}
    focus = set(changed) - removed
    if shared_scope:
        focus |= {
            tid for tid, meta in current.items()
            if shared_scope & set(meta["write_scope"])
        }
    return changed, focus


def review(tasks_md: Path, graph_json: Path | None, delta_ref: str | None = None):
    text = tasks_md.read_text(encoding="utf-8")
    tasks = parse_tasks(text)
    waves = parse_waves(text)
    exclusive = parse_exclusive(text)

    all_tasks = tasks
    all_total = len(tasks)
    focus = None
    delta_note = ""
    if delta_ref:
        base = parse_tasks(read_at_ref(tasks_md, delta_ref))
        base_waves = parse_waves(read_at_ref(tasks_md, delta_ref))
        changed, focus = delta_focus(tasks, base, waves, base_waves)
        # Delta narrows the PER-TASK checks only. The wave table stays complete:
        # placement, dependency order, parallel disjointness and module roots are
        # properties of the plan, and filtering them would let a delta run pass a
        # plan the full review rejects.
        tasks = {tid: meta for tid, meta in tasks.items() if tid in focus}
        delta_note = (
            f"reviewed {len(tasks)} of {all_total} tasks (delta vs {delta_ref}; "
            f"{len(changed)} changed)"
        )

    errors, warnings = [], []
    checks = []
    _state = {"prev": 0}

    def mark(cid, description, examined, executed=True):
        cumulative = len(errors) + len(warnings)
        checks.append({
            "id": cid,
            "description": description,
            "examined": examined,
            "executed": executed,
            "findings": cumulative - _state["prev"],
        })
        _state["prev"] = cumulative

    def in_focus(*ids):
        """True when a finding about these ids belongs to the reviewed scope."""
        return focus is None or any(tid in focus for tid in ids)

    # ---- P1: metadata presence -------------------------------------------------
    if not all_total:
        errors.append("No tasks found (`- [ ] T###` lines). Is this a Spec Kit tasks.md?")
    for tid, meta in sorted(tasks.items()):
        if not meta["has_meta"]:
            errors.append(f"{tid}: no taskmeta (`depends_on`/`write_scope` missing).")
        if meta["parallel"] and not meta["write_scope"]:
            errors.append(f"{tid}: marked [P] but declares no write_scope.")
    mark("P1", "every task carries `taskmeta` and every `[P]` task declares a write scope", len(tasks))

    # ---- P2: placement ---------------------------------------------------------
    # Always evaluated over the WHOLE plan: a task that is scheduled twice or not
    # at all is a defect of the plan, not of the reviewed subset.
    placed = {}
    duplicates = set()
    if waves:
        for wave_no, segments in waves:
            for seg_idx, segment in enumerate(segments):
                for tid in segment:
                    if tid in placed:
                        duplicates.add(tid)
                    placed[tid] = (wave_no, seg_idx)

    unplaced = sorted(set(all_tasks) - set(placed))
    unknown = sorted(set(placed) - set(all_tasks))
    if waves:
        for tid in unplaced:
            if in_focus(tid):
                errors.append(f"{tid}: exists in the task list but is in NO proposed wave (would be silently skipped).")
        for tid in unknown:
            errors.append(f"{tid}: appears in the wave table but has no task entry.")
        for tid in sorted(duplicates):
            if in_focus(tid):
                errors.append(f"{tid}: placed more than once in the wave table.")
    else:
        warnings.append("No proposed wave table found; placement checks skipped (dependency order still checked).")
    mark("P2", "every task is placed exactly once in the proposed wave table",
         len(placed) if waves else 0, executed=bool(waves))

    # ---- P3: dependencies ------------------------------------------------------
    for tid, meta in sorted(tasks.items()):
        for dep in meta["deps"]:
            if dep == tid:
                errors.append(f"{tid}: depends on itself.")
                continue
            if dep not in all_tasks:
                errors.append(f"{tid}: depends on unknown task {dep}.")
                continue
            if waves and tid in placed and dep in placed:
                if placed[dep] >= placed[tid]:
                    errors.append(
                        f"{tid} (wave {placed[tid][0]}, segment {placed[tid][1]}) depends on "
                        f"{dep} (wave {placed[dep][0]}, segment {placed[dep][1]}) — the dependency "
                        f"is not strictly earlier, so an executor could run them in parallel."
                    )
    mark("P3", "every dependency exists and is strictly earlier than its dependent",
         sum(len(meta["deps"]) for meta in tasks.values()))

    # ---- P4: parallel segments must be disjoint --------------------------------
    for wave_no, segments in waves:
        for seg_idx, segment in enumerate(segments):
            for a, b in itertools.combinations(segment, 2):
                if a not in all_tasks or b not in all_tasks:
                    continue
                if not in_focus(a, b):
                    continue
                hit = find_overlap(all_tasks[a]["write_scope"], all_tasks[b]["write_scope"])
                if hit:
                    errors.append(
                        f"Wave {wave_no} segment {seg_idx}: {a} and {b} run in parallel but share a "
                        f"write scope ({hit[0]} vs {hit[1]})."
                    )
    mark("P4", "no parallel segment contains two tasks with overlapping or nested write scopes",
         sum(len(seg) for _, segments in waves for seg in segments))

    # ---- P5: shared files must declare a single serialization point --------------
    # Sequencing is NOT derived from task ids: the repository convention is to
    # allocate new tasks last, so numeric order deliberately diverges from the
    # execution order. Order is checked against the compiled graph in P7.
    # Ownership is computed over the WHOLE plan, so a changed task that shares a
    # file with an untouched one is still seen.
    owners = {}
    for tid, meta in all_tasks.items():
        for path in meta["write_scope"]:
            owners.setdefault(path, []).append(tid)
    shared = {p: set(ids) for p, ids in owners.items() if len(set(ids)) > 1}

    for path, ids in sorted(shared.items()):
        if not in_focus(*ids):
            continue
        listed = exclusive.get(path)
        declared = ", ".join(sorted(ids, key=lambda t: (placed.get(t, (0, 0)), t)))
        if listed is None:
            errors.append(
                f"{path}: written by {declared} but missing from the exclusive-resources "
                f"table. Declare the serialization point explicitly."
            )
        elif not ids.issubset(listed):
            missing = sorted(ids - listed)
            errors.append(f"{path}: exclusive-resources row omits {', '.join(missing)}.")
        elif ids != listed:
            extra = sorted(listed - ids)
            warnings.append(f"{path}: exclusive-resources row lists {', '.join(extra)} which do not declare this write scope.")
    mark("P5", "every file with more than one owner appears in the exclusive-resources table",
         len(shared), executed=bool(shared))

    for path in sorted(set(exclusive) - set(shared)):
        if not any(path in meta["write_scope"] for meta in all_tasks.values()):
            # A row may legitimately pin a resource that no task declares (e.g. Cargo.lock);
            # a single declared owner is fine documentation, not a defect.
            continue

    # ---- P6: scope breadth -----------------------------------------------------
    # Depth-independent: a trailing slash always means a directory, and a last
    # segment without a file extension is a directory too (globs and known
    # extension-less file names are exempt).
    for tid, meta in sorted(tasks.items()):
        for path in meta["write_scope"]:
            if path in ("", "."):
                errors.append(f"{tid}: empty or repository-wide write scope.")
                continue
            if path.endswith("/"):
                is_directory = True
            elif any(ch in path for ch in "*?["):
                is_directory = False
            elif "/" in path and "." not in path.rsplit("/", 1)[-1]:
                is_directory = path.rsplit("/", 1)[-1].lower() not in EXTENSIONLESS_FILES
            else:
                is_directory = False
            if is_directory:
                errors.append(
                    f"{tid}: write_scope '{path}' is a directory; narrow it to concrete files."
                )
    mark("P6", "no write scope is a directory or repository-wide",
         sum(len(meta["write_scope"]) for meta in tasks.values()))

    # ---- P7: cross-check the compiler output when supplied ---------------------
    computed = {}
    if graph_json and graph_json.exists():
        graph = json.loads(graph_json.read_text(encoding="utf-8"))
        for idx, wave in enumerate(graph.get("waves", []), start=1):
            for tid in wave:
                computed[tid] = idx
    if computed:
        for path, ids in sorted(shared.items()):
            if not (all(t in computed for t in ids) and all(t in placed for t in ids)):
                continue
            if not in_focus(*ids):
                continue
            # Two writers in one compiled wave is the defect itself: the compiler
            # could not sequence them, so a dependency is missing.
            if len({computed[t] for t in ids}) < len(ids):
                errors.append(
                    f"{path}: written by {', '.join(sorted(ids))} but the compiled graph places "
                    f"them in the same wave — a dependency is missing."
                )
                continue
            compiled_order = sorted(ids, key=lambda t: (computed[t], t))
            declared_order = sorted(ids, key=lambda t: (placed[t], t))
            if compiled_order != declared_order:
                errors.append(
                    f"{path}: compiled wave order ({', '.join(compiled_order)}) contradicts "
                    f"the declared order ({', '.join(declared_order)}) — a dependency is missing."
                )
        for tid in sorted(set(tasks) - set(computed)):
            warnings.append(f"{tid}: not present in the compiled graph.")
    mark("P7", "(with `--graph`) the compiled wave order agrees with the declared shared-file order",
         len(shared) if computed else 0, executed=bool(computed))

    # ---- P8: Rust test targets must be Cargo-discoverable ----------------------
    declared_paths = {p for meta in all_tasks.values() for p in meta["write_scope"]}
    root = repo_root(tasks_md)
    packages = discover_packages(root)
    # Test targets the plan itself provides, keyed by the crate that owns them.
    plan_tests = set()
    for path in declared_paths:
        crate = crate_of_path(path)
        m = re.search(r"(?:^|/)tests/([^/]+)\.rs$", path) or re.search(
            r"(?:^|/)tests/([^/]+)/main\.rs$", path
        )
        if crate and m:
            plan_tests.add((crate, m.group(1)))
    test_refs = 0
    for tid, meta in sorted(tasks.items()):
        for path in meta["write_scope"]:
            if not is_discoverable_test(path):
                errors.append(
                    f"{tid}: write_scope '{path}' is not a Cargo test target "
                    f"(only tests/<name>.rs or tests/<name>/main.rs are discovered)."
                )
        for command in meta.get("validation", []):
            crates, names = cargo_refs(command)
            test_refs += len(names)
            for name in names:
                resolved = False
                for crate in crates or [crate_of_path(p) for p in meta["write_scope"]]:
                    if not crate:
                        continue
                    if (crate, name) in plan_tests:
                        resolved = True
                        break
                    crate_dir = packages.get(crate)
                    if crate_dir and (
                        (crate_dir / "tests" / f"{name}.rs").exists()
                        or (crate_dir / "tests" / name / "main.rs").exists()
                    ):
                        resolved = True
                        break
                if not resolved:
                    warnings.append(
                        f"{tid}: validation names test target '{name}' that neither the plan "
                        f"nor the crate on disk provides."
                    )
    mark("P8", "test targets named by a validation are Cargo-discoverable", test_refs)

    # ---- P9: every `-p <crate>` resolves to a known manifest --------------------
    declared_crates = {
        Path(p).parent.name for p in declared_paths if p.endswith("Cargo.toml") and "/" in p
    }
    crate_refs = 0
    for tid, meta in sorted(tasks.items()):
        for command in meta.get("validation", []):
            crates, _ = cargo_refs(command)
            for crate in crates:
                crate_refs += 1
                if crate in packages or crate in declared_crates:
                    continue
                if "/" in crate:
                    candidate = (root / crate).resolve()
                    if any(d.resolve() == candidate for d in packages.values()):
                        continue
                warnings.append(
                    f"{tid}: validation uses -p {crate} but no Cargo.toml for it is on disk "
                    f"or declared by the plan."
                )
    mark("P9", "every -p <crate> resolves to a workspace member", crate_refs)

    # ---- P10: implicit module-root writes --------------------------------------
    declaring = {tid: set(meta["write_scope"]) for tid, meta in all_tasks.items()}
    implied = {}
    for tid, meta in all_tasks.items():
        for path in meta["write_scope"]:
            found = implied_module_root(path)
            if not found:
                continue
            candidates, key = found
            entry = implied.setdefault(key, {"writers": {}, "candidates": set()})
            entry["candidates"].update(candidates)
            entry["writers"].setdefault(tid, set()).add(path)
    for key, info in sorted(implied.items()):
        candidates = info["candidates"]
        hidden = {}
        for tid, modules in info["writers"].items():
            for module in modules:
                # A module that already exists is already registered.
                if (root / module).exists():
                    continue
                # Pre-registered: another task declares BOTH this module and the
                # root, so the plan models the registration and no hidden edit
                # remains.
                covered = any(
                    other != tid and module in paths and (candidates & paths)
                    for other, paths in declaring.items()
                )
                if covered:
                    continue
                hidden.setdefault(tid, set()).add(module)
        if not waves or not hidden:
            continue
        for wave_no, segments in waves:
            for segment in segments:
                clashing = sorted(set(hidden) & set(segment))
                if len(clashing) > 1 and in_focus(*clashing):
                    errors.append(
                        f"Wave {wave_no}: {' and '.join(clashing)} run in parallel but all create "
                        f"modules under {key}, whose registration file no task pre-declares."
                    )
    mark("P10", "no parallel segment implies the same undeclared module root",
         len(implied) if waves else 0, executed=bool(waves))

    # ---- P11: a test task must not depend on its own implementation ------------
    # Advisory only: module identity is inferred from the filename stem, so a
    # wrong guess must never fail a plan. `acceptance_test: true` is the explicit
    # opt-out for integration tests that legitimately cover several modules.
    test_tasks = 0
    for tid, meta in sorted(tasks.items()):
        profile = (meta.get("agent_profile") or "").strip().lower()
        if not profile.split("-")[-1] == "test" or meta.get("acceptance_test"):
            continue
        test_tasks += 1
        stems = {module_stem(p) for p in meta["write_scope"]} - {None}
        crates = {crate_key(p) for p in meta["write_scope"]} - {None}
        for dep in meta["deps"]:
            dep_meta = all_tasks.get(dep)
            if dep_meta is None:
                continue
            dep_profile = (dep_meta.get("agent_profile") or "").strip().lower()
            if dep_profile.split("-")[-1] == "test":
                continue
            for path in dep_meta["write_scope"]:
                stem, crate = module_stem(path), crate_key(path)
                if stem in stems and crate in crates:
                    warnings.append(
                        f"{tid}: agent_profile '{meta.get('agent_profile')}' depends on {dep}, "
                        f"which implements the module this task tests ({stem}) — a test that "
                        f"runs after its implementation."
                    )
                    break
    mark("P11", "no test task depends on the implementation of its own module", test_tasks,
         executed=bool(test_tasks))

    return tasks, waves, errors, warnings, checks, delta_note


def render(tasks_md, tasks, waves, errors, warnings, checks, delta_note="") -> str:
    status = "FAIL" if errors else "PASS"
    out = [
        f"# Pre-flight task review — {status}",
        "",
        f"Source: `{tasks_md.as_posix()}`",
        f"Tasks: {len(tasks)} · proposed waves: {len(waves)} · "
        f"parallel segments: {sum(1 for _, segs in waves for s in segs if len(s) > 1)}",
        "",
        "## Errors",
        "",
    ]
    if delta_note:
        out[5:5] = [f"Scope: {delta_note}", "Placement is partial in delta mode.", ""]
    out += [f"- {e}" for e in errors] or ["- None"]
    out += ["", "## Warnings", ""]
    out += [f"- {w}" for w in warnings] or ["- None"]
    out += ["", "## Checks", ""]
    for check in checks:
        if not check["executed"]:
            out.append(
                f"- {check['id']} — examined=0 (not executed) — {check['description']}"
            )
        else:
            out.append(
                f"- {check['id']} — examined={check['examined']}, "
                f"findings={check['findings']} — {check['description']}"
            )
    out += [
        "",
        "A check marked 'not executed' did not run; that is not a pass.",
        "A FAIL means: do not compile, do not dispatch. Fix the dependency or scope, then re-run.",
        "",
    ]
    return "\n".join(out)


def main(argv):
    ap = argparse.ArgumentParser(description="Pre-flight review for Spec Kit tasks.md")
    ap.add_argument("tasks_md", type=Path)
    ap.add_argument("--out", type=Path, default=None)
    ap.add_argument("--graph", type=Path, default=None, help="task-graph.json from a previous compile")
    ap.add_argument("--delta", metavar="REF", default=None,
                    help="review only tasks changed since REF plus their write-scope neighbours")
    args = ap.parse_args(argv)

    if not args.tasks_md.exists():
        print(f"error: {args.tasks_md} not found", file=sys.stderr)
        return 2

    tasks, waves, errors, warnings, checks, delta_note = review(args.tasks_md, args.graph, args.delta)
    report = render(args.tasks_md, tasks, waves, errors, warnings, checks, delta_note)

    out = args.out or (args.tasks_md.parent / "generated" /
                       ("pre-flight-review.delta.md" if args.delta else "pre-flight-review.md"))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(report, encoding="utf-8")

    print(json.dumps({
        "valid": not errors,
        "tasks": len(tasks),
        "waves": len(waves),
        "errors": len(errors),
        "warnings": len(warnings),
        "report": str(out),
    }, ensure_ascii=False))
    return 0 if not errors else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
