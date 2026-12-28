"""Rust path inference for the task-compiler.

Pure functions from a path to what it implies: which package owns it, whether a
path under `tests/` is a Cargo test target, which crate a cargo command names,
which module a file implements, and which module root a new file implies. They
live here so the preflight's checks and any other consumer share one
implementation, and so the checks file does not carry path parsing.
"""
from __future__ import annotations

import os
import re
from pathlib import Path

EXTENSIONLESS_FILES = {
    "makefile", "dockerfile", "containerfile", "license", "licence",
    "readme", "changelog", "codeowners", "rakefile", "gemfile", "procfile",
    "justfile", "vagrantfile", "authors", "notice",
}

# Directories that never hold a workspace manifest we care about.
PRUNE_DIRS = {"target", "node_modules", ".git", ".venv", "venv", "dist", "build"}
CARGO_NAME_RE = re.compile(r"^\s*name\s*=\s*\"([^\"]+)\"", re.MULTILINE)

def discover_packages(root: Path, cap: int = 400):
    """Return {package_name: crate_dir} for Cargo.toml files under root."""
    found = {}
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in PRUNE_DIRS]
        if "Cargo.toml" not in filenames:
            continue
        manifest = Path(dirpath) / "Cargo.toml"
        try:
            text = manifest.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        section = text.split("[package]", 1)
        if len(section) < 2:
            continue
        m = CARGO_NAME_RE.search(section[1])
        if m:
            found.setdefault(m.group(1), manifest.parent)
        if len(found) >= cap:
            break
    return found



def is_discoverable_test(path: str) -> bool:
    """A path under a crate's tests/ dir is a Cargo test target only at depth 1."""
    parts = path.split("/")
    if "tests" not in parts:
        return True
    i = len(parts) - 1 - parts[::-1].index("tests")
    if "src" in parts[:i]:
        # A source module that happens to be named `tests` is not a test target.
        return True
    rest = parts[i + 1:]
    if len(rest) == 1 and rest[0].endswith(".rs"):
        return True
    if len(rest) == 2 and rest[1] == "main.rs":
        return True
    return False


CARGO_CRATE_RE = re.compile(r"(?:^|\s)(?:-p|--package)\s+(\S+)")
CARGO_TEST_RE = re.compile(r"--test\s+(\S+)")


def cargo_refs(command: str):
    """Return (crates, test targets) for a cargo command; empty for anything else."""
    if "cargo" not in command:
        return [], []
    return CARGO_CRATE_RE.findall(command), CARGO_TEST_RE.findall(command)


def crate_of_path(path: str):
    """Return the crate directory name for a path containing a crates/ segment."""
    parts = path.split("/")
    if "crates" not in parts:
        return None
    i = len(parts) - 1 - parts[::-1].index("crates")
    return parts[i + 1] if i + 1 < len(parts) else None



def crate_key(path: str):
    """Identify the crate (or crate-less root) a path belongs to.

    ``crates/demo/src/foo.rs`` and ``crates/demo/tests/foo.rs`` share the key
    ``demo``. A workspace-root crate (``src/foo.rs`` / ``tests/foo.rs``) shares
    the key ``.``. Unit roots (``run_operation/src/foo.rs``) share their prefix.
    """
    crate = crate_of_path(path)
    if crate:
        return crate
    for marker in ("src/", "tests/"):
        idx = path.find(marker)
        if idx == 0:
            return "."
        if idx > 0:
            return path[: idx - 1]
    return None


def module_stem(path: str):
    """Return the module a path implements or tests, by filename stem.

    ``tests/foo.rs``, ``tests/foo/main.rs``, ``src/foo.rs`` and ``src/foo/mod.rs``
    all identify module ``foo``. Crate roots (``lib.rs``, ``main.rs``) identify
    nothing, so they never match a test.
    """
    parts = path.split("/")
    if "tests" in parts:
        i = len(parts) - 1 - parts[::-1].index("tests")
        rest = parts[i + 1:]
        if len(rest) == 1 and rest[0].endswith(".rs"):
            return rest[0][:-3]
        if len(rest) == 2 and rest[1] == "main.rs":
            return rest[0]
        return None
    if not path.endswith(".rs"):
        return None
    stem = parts[-1][:-3]
    if stem in ("lib", "main"):
        return None
    if stem == "mod":
        parent = parts[-2] if len(parts) > 1 else None
        return parent if parent not in ("src", "tests") else None
    return stem


def implied_module_root(scope: str):
    """Return (candidate root paths, key) for an implicit module registration.

    ``X/src/foo.rs`` implies ``X/src/lib.rs`` or ``X/src/main.rs``;
    ``X/src/dir/bar.rs`` implies ``X/src/dir/mod.rs``. A file that is already a
    root returns None.
    """
    parts = scope.split("/")
    if "src" not in parts:
        return None
    i = len(parts) - 1 - parts[::-1].index("src")
    rest = parts[i + 1:]
    if not rest or not rest[-1].endswith(".rs"):
        return None
    if rest[-1] in ("lib.rs", "main.rs", "mod.rs"):
        return None
    if len(rest) == 1:
        base = "/".join(parts[: i + 1])
        return ([base + "/lib.rs", base + "/main.rs"], base + "/{lib.rs|main.rs}")
    base = "/".join(parts[: i + len(rest)])
    return ([base + "/mod.rs"], base + "/mod.rs")


