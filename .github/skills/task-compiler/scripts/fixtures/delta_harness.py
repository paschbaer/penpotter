"""Delta harness for the fixture runner.

Builds a throwaway git repository in the temp directory so the delta cases never
touch the workspace, and runs the preflight against it.
"""
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREFLIGHT = HERE.parent / "preflight_review.py"

# Escape-free line endings: the mutations below must work on a CRLF working tree
# and on an LF clone, so the text is normalised to LF before patching and the
# original ending is restored afterwards.
CRLF = chr(13) + chr(10)
LF = chr(10)


def git(args, cwd: Path):
    return subprocess.run(["git", *args], cwd=str(cwd), capture_output=True, text=True)


def apply_mutation(case, plan: Path):
    """Apply the case's mutation to the working copy of the plan."""
    mutate = case.get("mutate")
    if not mutate:
        return
    raw = plan.read_bytes().decode("utf-8")
    eol = CRLF if CRLF in raw else LF
    norm = raw.replace(CRLF, LF)
    if mutate == "whitespace":
        norm = norm.replace(LF + LF + "- [ ]", LF + LF + LF + "- [ ]")
    elif mutate == "replace":
        pairs = case["replace"]
        pairs = pairs if isinstance(pairs, list) else [pairs]
        for old, new in pairs:
            norm = norm.replace(old, new)
    elif mutate == "drop_task":
        target = case["drop_task"]
        kept, skipping = [], False
        for line in norm.splitlines(keepends=True):
            if line.startswith(f"- [ ] {target}"):
                skipping = True
                continue
            if skipping and line.startswith("- [ ] "):
                skipping = False
            if not skipping:
                kept.append(line)
        norm = "".join(kept)
    else:
        raise ValueError(f"unknown mutation {mutate!r}")
    plan.write_bytes(norm.replace(LF, eol).encode("utf-8"))


def delta_case(case, tmp: Path):
    """Run --delta against a throwaway git repository.

    The repository lives in the temp directory, never in the workspace: a test
    must not depend on the developer's commits and must not create one.
    """
    repo = tmp / ("repo-" + case["name"])
    repo.mkdir(parents=True, exist_ok=True)
    plan = repo / "tasks.md"
    plan.write_bytes((HERE / case["fixture"]).read_bytes())
    init = git(["init", "-q"], repo)
    if init.returncode != 0:
        return False, f"git init failed: {init.stderr.strip()[:120]}"
    git(["add", "tasks.md"], repo)
    commit = git(["-c", "user.email=t@example.invalid", "-c", "user.name=fixture",
                  "commit", "-qm", "base"], repo)
    if commit.returncode != 0:
        return False, f"git commit failed: {commit.stderr.strip()[:120]}"

    apply_mutation(case, plan)

    report = repo / "report.md"
    ref = case.get("ref", "HEAD")
    proc = subprocess.run(
        [sys.executable, str(PREFLIGHT), str(plan), "--out", str(report), "--delta", ref],
        capture_output=True, text=True,
    )
    expect = case["expect"]
    failures = []
    if "exit_code" in expect and proc.returncode != expect["exit_code"]:
        failures.append(f"exit {proc.returncode} != {expect['exit_code']}: {proc.stderr.strip()[:160]}")
    if "stderr_contains" in expect and expect["stderr_contains"] not in (proc.stderr or ""):
        failures.append(f"stderr does not mention {expect['stderr_contains']!r}: {(proc.stderr or '').strip()[:160]}")
    text = report.read_text(encoding="utf-8") if report.exists() else ""
    for needle in expect.get("report_contains", []):
        if needle not in text:
            failures.append(f"report does not contain {needle!r}")
    for needle in expect.get("report_not_contains", []):
        if needle in text:
            failures.append(f"report unexpectedly contains {needle!r}")
    return (not failures), ("; ".join(failures) if failures else "expectation met")
