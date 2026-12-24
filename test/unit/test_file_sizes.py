# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Files stay small (.claude/CLAUDE.md "Files stay small and split by
subject", user 2026-12-21): no program file over 1,500 lines and no test
file over 2,000. A file that grows past the limit is split by subject, never
by line count alone. Files are the ones git tracks; generated build output is
not tracked. The Python files count too, the tools/ ones included (job 65, once
server.py was split by subject). Pure file reading; no Qt."""

from __future__ import annotations

from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_PROGRAM_LIMIT = 1500
_TEST_LIMIT = 2000
_EXTENSIONS = (".rs", ".qml", ".js", ".cpp", ".h", ".py")
_ROOTS = ("native/", "qml/", "plugins/", "action_plugins/", "tools/")


def _is_test(path: str) -> bool:
    name = path.rsplit("/", 1)[-1]
    return (
        "/tests/" in path
        or "/testdata/" in path
        or name in ("tests.rs", "tests.js")
        or name.endswith("_tests.rs")
        or name.startswith("tst_")
        or "/test/" in path
    )


def _tracked() -> list[str]:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

    done = proc_tree.run(
        ["git", "ls-files", "--", *_ROOTS], timeout=60, cwd=_ROOT, text=True
    )
    assert done.returncode == 0, done.stderr
    out = done.stdout
    return [p for p in out.splitlines() if p.endswith(_EXTENSIONS)]


def _lines(path: str) -> int:
    with open(_ROOT / path, "rb") as f:
        return sum(1 for _ in f)


def test_no_program_file_is_over_the_limit() -> None:
    over = [
        f"{path}: {n} lines (limit {_PROGRAM_LIMIT})"
        for path in _tracked()
        if not _is_test(path) and (n := _lines(path)) > _PROGRAM_LIMIT
    ]
    assert not over, "Split these by subject:\n" + "\n".join(over)


def test_no_test_file_is_over_the_limit() -> None:
    over = [
        f"{path}: {n} lines (limit {_TEST_LIMIT})"
        for path in _tracked()
        if _is_test(path) and (n := _lines(path)) > _TEST_LIMIT
    ]
    assert not over, "Split these by subject:\n" + "\n".join(over)
