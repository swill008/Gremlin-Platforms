# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Temporary code has a removal plan (user 2026-12-12: "I dont want dead code
in the final product"; .claude/CLAUDE.md "Temporary code has a removal plan").

The tracker is claude/plans/rust-port-temporary-code.md: one row per piece
(TMP-n, what, files, removed at, status). The code carries a comment
`TEMP (TMP-n): removed at <stage or trigger>`. This test checks the two agree:

1. every TEMP marker in the program, tests and tools is well formed and names
   a row;
2. every row's files exist (a glob must match a file), and a row marked
   `removed` has no marker left;
3. the J3 gate: once the flag file claude/plans/rust-port-j3-gate.flag exists
   (the J3 batch creates it first), no row may still be `open`. Until then
   the check is skipped.

Pure file reading; no Qt."""

from __future__ import annotations

import functools
import os
import re
import shutil
import subprocess
from collections.abc import Iterator
from pathlib import Path

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = Path(__file__).resolve().parents[2]
_TRACKER = _ROOT / "claude" / "plans" / "rust-port-temporary-code.md"
# Created by the J3 batch (stage J, "The switch"): turns the open-row check on.
_J3_GATE = _ROOT / "claude" / "plans" / "rust-port-j3-gate.flag"

_SCAN = (
    "gremlin",
    "native/crates",
    "qml",
    "test",
    "tools",
    "action_plugins",
    "joystick_gremlin.py",
    "input_tester.py",
)
_SUFFIXES = {".py", ".pyi", ".rs", ".cpp", ".h", ".qml", ".js", ".toml"}
_SKIP_DIRS = {"target", "__pycache__", ".git", "node_modules", ".pytest_cache"}
_ANY = re.compile(r"TEMP \(TMP-")
_GOOD = re.compile(r"TEMP \(TMP-(\d+)\): removed at \S")
_ROW = re.compile(r"^\| (TMP-\d+) \|(.*)\|\s*$")
_TICKED = re.compile(r"`([^`\n]+)`")
_STATUSES = {"open", "removed", "kept"}
_THIS = Path(__file__).resolve()


def _rows() -> dict[str, dict[str, object]]:
    rows: dict[str, dict[str, object]] = {}
    for line in _TRACKER.read_text(encoding="utf-8").splitlines():
        m = _ROW.match(line)
        if not m:
            continue
        cells = [c.strip() for c in m.group(2).split(" | ")]
        # Ref | what | files | removed at | status | notes (the ref is group 1)
        assert len(cells) == 5, (
            f"{m.group(1)}: expected 6 columns, got {len(cells) + 1}"
        )
        what, files, removed_at, status, _notes = cells
        rows[m.group(1)] = {
            "what": what,
            "files": _TICKED.findall(files),
            "at": removed_at,
            "status": status,
        }
    return rows


def _scan_files() -> Iterator[Path]:
    for entry in _SCAN:
        base = _ROOT / entry
        if base.is_file():
            yield base
            continue
        for folder, dirs, names in os.walk(base):
            dirs[:] = [d for d in dirs if d not in _SKIP_DIRS]
            for name in names:
                path = Path(folder) / name
                if path.suffix in _SUFFIXES and path.resolve() != _THIS:
                    yield path


def _markers_by_git() -> tuple[tuple[Path, int, str], ...] | None:
    """The same markers from one `git grep` (tracked files and new ones, not
    ignored). None when git can't answer, and the files are read instead.

    Why (2026-12-12): reading 36 MB of source file by file kept the main thread
    in `open()` on the same line, which the stall watch reads as "not moving"; on
    a cold file cache under load that stalled the test after 10 s, and the
    second run (warm cache) passed. A wait on a subprocess is not a stall."""
    if shutil.which("git") is None or not (_ROOT / ".git").exists():
        return None
    try:
        done = proc_tree.run(
            ["git", "grep", "-F", "-I", "-n", "--untracked", "-e", "TEMP (TMP-",
             "--", *_SCAN],
            cwd=_ROOT, timeout=300,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    if done.returncode not in (0, 1):
        return None
    found = []
    for raw in done.stdout.decode("utf-8", errors="replace").splitlines():
        name, _, rest = raw.partition(":")
        number, _, line = rest.partition(":")
        path = _ROOT / name
        parts = set(name.split("/"))
        if (
            path.suffix in _SUFFIXES
            and not parts & _SKIP_DIRS
            and path.resolve() != _THIS
            and number.isdigit()
            and _ANY.search(line)
        ):
            found.append((path, int(number), line.rstrip("\r")))
    return tuple(found)


@functools.cache
def _markers() -> tuple[tuple[Path, int, str], ...]:
    """Every TEMP marker line. Cached: the three tests share one scan of about
    36 MB of source (git's, or the files read as bytes and decoded only where a
    marker is)."""
    by_git = _markers_by_git()
    if by_git is not None:
        return by_git
    found = []
    for path in _scan_files():
        try:
            raw = path.read_bytes()
        except OSError:
            continue
        if b"TEMP (TMP-" not in raw:
            continue
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            continue
        for number, line in enumerate(text.splitlines(), 1):
            if _ANY.search(line):
                found.append((path, number, line))
    return tuple(found)


def test_tracker_table_is_well_formed() -> None:
    rows = _rows()
    assert rows, "no TMP rows found in the tracker"
    for ref, row in rows.items():
        assert row["status"] in _STATUSES, f"{ref}: status {row['status']!r}"
        assert row["files"], f"{ref}: no files named"
        assert row["at"], f"{ref}: no removal stage"
    numbers = [int(r.split("-")[1]) for r in rows]
    assert len(numbers) == len(set(numbers)), "a TMP number is used twice"


def test_every_marker_is_well_formed_and_has_a_row() -> None:
    rows = _rows()
    problems = []
    for path, number, line in _markers():
        where = f"{path.relative_to(_ROOT).as_posix()}:{number}"
        m = _GOOD.search(line)
        if not m:
            problems.append(f"{where}: not `TEMP (TMP-n): removed at <stage>`")
        elif f"TMP-{m.group(1)}" not in rows:
            problems.append(f"{where}: TMP-{m.group(1)} has no tracker row")
    assert not problems, "\n".join(problems)


def test_every_row_has_its_files_and_removed_rows_have_no_marker() -> None:
    rows = _rows()
    problems = []
    for ref, row in rows.items():
        for pattern in row["files"]:
            if not any(_ROOT.glob(str(pattern))):
                problems.append(f"{ref}: no file matches {pattern}")
    marked: dict[str, int] = {}
    for _path, _number, line in _markers():
        m = _GOOD.search(line)
        if m:
            marked[f"TMP-{m.group(1)}"] = marked.get(f"TMP-{m.group(1)}", 0) + 1
    for ref, row in rows.items():
        if row["status"] == "removed" and ref in marked:
            problems.append(f"{ref}: marked removed but {marked[ref]} marker(s) remain")
        if row["status"] == "open" and "stays as a test reference" not in str(
            row["at"]
        ):
            # A whole-file or piece row is marked in code; test groups and
            # frozen references (globs of test files) carry no comment.
            is_test_group = all(
                str(p).startswith(("test/", "native/crates/ui/src/**/testdata/"))
                for p in row["files"]
            )
            if not is_test_group and ref not in marked:
                problems.append(f"{ref}: open but no TEMP marker in the code")
    assert not problems, "\n".join(problems)


@pytest.mark.skipif(
    not _J3_GATE.exists(),
    reason="J3 gate off: create claude/plans/rust-port-j3-gate.flag to turn it on",
)
def test_j3_gate_no_row_is_open() -> None:
    open_rows = [r for r, row in _rows().items() if row["status"] == "open"]
    assert not open_rows, (
        f"temporary code still open at the J3 gate: {', '.join(open_rows)}"
    )
