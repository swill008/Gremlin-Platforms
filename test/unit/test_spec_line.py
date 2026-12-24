# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Change control: every commit that touches program code names the spec it
follows (`Spec: <page> <refs>`) or says it changes no behaviour
(`Spec: none (no behaviour change)`). Checked for the commits made since
this test was added (older history is left as it is). See the change
control section of .claude/CLAUDE.md and claude/program-map/README.md."""

from __future__ import annotations

import re
import shutil
import subprocess
from pathlib import Path

import pytest

_ROOT = Path(__file__).resolve().parents[2]
_THIS = "test/unit/test_spec_line.py"
_PROGRAM = (
    "qml/",
    "action_plugins/",
    "dill/",
    "vigem/",
    "vjoy/",
    "theme/",
    "native/",
    "plugins/",
)
_SPEC = re.compile(r"^Spec:\s*\S", re.MULTILINE)

# Commits allowed without a Spec line, each with the reason (user, 2026-12-20:
# "ok" to a documented exemption instead of rewriting history). Only
# intermediate snapshots inside a batch whose later commits carry the Spec
# line belong here; a test below checks every listed commit exists.
_EXEMPT = {
    "b8d6fe1a713a8f5b0acf62a2aa8d5b89f5586993": (
        "intermediate snapshot inside batch act/v216-plug (to-do 216, value "
        "boxes); its final commit 2d87416d7 carries Spec: 13-control-api S129"
    ),
    "fe50ce722bb6482fcd242306f4912900cc1e1afd": (
        "intermediate snapshot inside batch act/menusep (to-do 216/S51, menu "
        "separators); its final commit a93fff75e carries Spec: 15-plugins S51"
    ),
    "73aaee04121e5fe7b50264b0e3efc70db6183979": (
        "records commit whose only code change is a use-line reorder by cargo fmt "
        "in os_win osc_net/tests.rs (no behaviour change)"
    ),
    "af1c5898fb496069ca50bf7cf38c9038f6e82e95": (
        "fmt-only merge fix on merge-big (cargo fmt, no behaviour change)"
    ),
    "98697b630d12013331b2f548e1ac8d01860de754": (
        "comment-only merge fix on merge-big (rewording after a merge)"
    ),
    "b99da7c366212e4a3701abc0defb2db1b0045641": (
        "merge-big compile fixes and pack_owners/qt_base comment indent: "
        "no behaviour change"
    ),
    "f2d3c36b8c6956c71d4747758c387e4df1230b71": (
        "ui tests only: the flow() helper's SavedFlow literal gets STORE "
        "a957f1d41's stick: None (one-line diff); it follows a957f1d41's rows, "
        "Spec: 16 S180, S184; 08 S120"
    ),
    "788ddbbbd38900fb0e4ebbbabf5d40298f8912c9": (
        "its body records Spec: 16 S180, S184; 08 S120, but not at the start "
        "of a line (the cut fills SavedFlow.stick, the user's Q3 a)"
    ),
}


def _git(*args: str) -> str:
    done = subprocess.run(
        ["git", *args],
        cwd=_ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=300,
    )
    if done.returncode != 0:
        pytest.skip(f"git {args[0]} failed: {done.stderr.strip()}")
    return done.stdout


def _touches_program(paths: list[str]) -> bool:
    return any(p.startswith(_PROGRAM) for p in paths if p)


def _commits_since_added() -> list[tuple[str, str, list[str]]]:
    """(sha, message, changed paths) for each commit after the one that
    added this test, oldest first."""
    added = _git("log", "--diff-filter=A", "--format=%H", "--", _THIS).split()
    if not added:
        return []  # not committed yet: nothing to check
    base = added[-1]
    out = _git(
        "log",
        "--reverse",
        "--format=%x1e%H%x1f%B%x1f",
        "--name-only",
        f"{base}..HEAD",
    )
    commits = []
    for record in out.split("\x1e"):
        if not record.strip():
            continue
        sha, message, files = (record.split("\x1f") + ["", ""])[:3]
        commits.append((sha.strip(), message, [f.strip() for f in files.splitlines()]))
    return commits


@pytest.mark.skipif(shutil.which("git") is None, reason="git not installed")
def test_program_commits_name_their_spec() -> None:
    if not (_ROOT / ".git").exists():
        pytest.skip("not a git checkout")
    missing = [
        f"{sha[:8]} {message.strip().splitlines()[0] if message.strip() else ''}"
        for sha, message, paths in _commits_since_added()
        if _touches_program(paths) and not _SPEC.search(message) and sha not in _EXEMPT
    ]
    assert not missing, (
        "Commits that change program code need a 'Spec: <page> <refs>' line "
        "(or 'Spec: none (no behaviour change)'):\n" + "\n".join(missing)
    )


def test_the_rule_reads_spec_lines() -> None:
    assert _SPEC.search("Fix a thing\n\nSpec: 06 S28, Q8\n")
    assert _SPEC.search("Tidy\n\nSpec: none (no behaviour change)\n")
    assert not _SPEC.search("Fix a thing\n\nNo spec here\n")
    assert not _SPEC.search("Spec:\n")
    assert _touches_program(["qml/Main.qml"])
    assert _touches_program(["plugins/elite-dangerous/ui/Main.qml"])
    assert _touches_program(["vjoy/vJoyInterface.dll"])
    assert not _touches_program(["gremlin/profile.py", "joystick_gremlin.py"])
    assert _touches_program(["theme/Gremlin/Menus/ContextMenu.qml"])
    assert _touches_program(["native/crates/core/src/lib.rs"])
    assert _touches_program(["native/Cargo.lock"])
    assert not _touches_program(["claude/todo.md", "test/unit/x.py"])


@pytest.mark.skipif(shutil.which("git") is None, reason="git not installed")
def test_every_exempt_commit_exists() -> None:
    """An exemption names a real commit; a typo or a rewritten history fails."""
    if not (_ROOT / ".git").exists():
        pytest.skip("not a git checkout")
    for sha, reason in _EXEMPT.items():
        assert reason.strip(), sha
        done = subprocess.run(
            ["git", "cat-file", "-e", f"{sha}^{{commit}}"],
            cwd=_ROOT,
            capture_output=True,
            timeout=60,
        )
        assert done.returncode == 0, f"exempt commit {sha[:8]} not found"
