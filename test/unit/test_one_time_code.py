# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""One-time code is tracked (.claude/CLAUDE.md "One-time code", user 2026-10-11;
BINDING-FLOW contract section 8; proposal 55).

Code that runs once or reads an old layout carries a comment
`ONE-TIME (OT-n): <what>` (`// ONE-TIME (OT-n): ...` in Rust, QML and JS,
`# ONE-TIME (OT-n): ...` in Python), and claude/todo.md has an entry for OT-n
under "One-time code": one table row (ref, what it does, files and functions,
when it can go, status). This test checks the two agree:

1. every ONE-TIME marker in the program, tests and tools is well formed and its
   OT-n has an entry;
2. every entry is well formed, names files that exist, and an open entry has a
   marker left in the code; a removed entry has none.

The first one-time code is the converter from the layout before the Binding
Flow Editor (OT-8). The test stays after OT-8 goes: it guards every later
one-time entry. Pure file reading; no Qt."""

from __future__ import annotations

import functools
import os
import re
import shutil
import subprocess
from collections.abc import Iterable, Iterator
from pathlib import Path

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = Path(__file__).resolve().parents[2]
_TODO = _ROOT / "claude" / "todo.md"
_SECTION = "## One-time code"

_SCAN = (
    "native/crates",
    "qml",
    "test",
    "tools",
    "action_plugins",
)
_SUFFIXES = {".py", ".pyi", ".rs", ".cpp", ".h", ".qml", ".js", ".toml"}
_SKIP_DIRS = {"target", "__pycache__", ".git", "node_modules", ".pytest_cache"}
_ANY = re.compile(r"ONE-TIME \(OT-")
_GOOD = re.compile(r"ONE-TIME \(OT-(\d+)\): \S")
_ROW = re.compile(r"^\| (OT-\d+) \|(.*)\|\s*$")
_TICKED = re.compile(r"`([^`\n]+)`")
_STATUSES = {"open", "removed"}
_THIS = Path(__file__).resolve()


def parse_rows(text: str) -> dict[str, dict[str, object]]:
    """The entries of the "One-time code" section: ref -> what, files, when, status."""
    rows: dict[str, dict[str, object]] = {}
    inside = False
    for line in text.splitlines():
        if line.startswith("## "):
            inside = line.strip() == _SECTION
            continue
        m = _ROW.match(line) if inside else None
        if not m:
            continue
        cells = [c.strip() for c in m.group(2).split(" | ")]
        # Ref | what it does | files and functions | when it can go | status
        assert len(cells) == 4, f"{m.group(1)}: expected 5 columns, got {len(cells) + 1}"
        what, files, when, status = cells
        rows[m.group(1)] = {
            "what": what,
            # Backticked paths (with a `/`); backticked function names are not files.
            "files": [t for t in _TICKED.findall(files) if "/" in t],
            "when": when,
            "status": status,
        }
    return rows


def marker_ref(line: str) -> str | None:
    """The OT-n a well-formed marker names; None when the line is not well formed."""
    m = _GOOD.search(line)
    if not m:
        return None
    return f"OT-{m.group(1)}"


def problems(
    markers: Iterable[tuple[str, str]], rows: dict[str, dict[str, object]]
) -> list[str]:
    """What is wrong between the markers (place, line) and the entries."""
    found: list[str] = []
    marked: set[str] = set()
    for where, line in markers:
        ref = marker_ref(line)
        if ref is None:
            found.append(f"{where}: not `ONE-TIME (OT-n): <what>`")
        elif ref not in rows:
            found.append(f"{where}: {ref} has no entry under \"One-time code\" in claude/todo.md")
        else:
            marked.add(ref)
    for ref, row in rows.items():
        if row["status"] == "open" and ref not in marked:
            found.append(f"{ref}: open but no ONE-TIME marker in the code")
        if row["status"] == "removed" and ref in marked:
            found.append(f"{ref}: marked removed but markers remain")
    return found


def _scan_files() -> Iterator[Path]:
    for entry in _SCAN:
        base = _ROOT / entry
        for folder, dirs, names in os.walk(base):
            dirs[:] = [d for d in dirs if d not in _SKIP_DIRS]
            for name in names:
                path = Path(folder) / name
                if path.suffix in _SUFFIXES and path.resolve() != _THIS:
                    yield path


def _markers_by_git() -> tuple[tuple[str, str], ...] | None:
    """The markers from one `git grep` (tracked files and new ones, not ignored); None
    when git can't answer, and the files are read instead (the reason is
    test_temporary_code.py's: a wait on a subprocess is not a stall)."""
    if shutil.which("git") is None or not (_ROOT / ".git").exists():
        return None
    try:
        done = proc_tree.run(
            ["git", "grep", "-F", "-I", "-n", "--untracked", "-e", "ONE-TIME (OT-",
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
        if (
            path.suffix in _SUFFIXES
            and not set(name.split("/")) & _SKIP_DIRS
            and path.resolve() != _THIS
            and number.isdigit()
            and _ANY.search(line)
        ):
            found.append((f"{name}:{number}", line.rstrip("\r")))
    return tuple(found)


@functools.cache
def _markers() -> tuple[tuple[str, str], ...]:
    by_git = _markers_by_git()
    if by_git is not None:
        return by_git
    found = []
    for path in _scan_files():
        try:
            raw = path.read_bytes()
        except OSError:
            continue
        if b"ONE-TIME (OT-" not in raw:
            continue
        text = raw.decode("utf-8", errors="replace")
        for number, line in enumerate(text.splitlines(), 1):
            if _ANY.search(line):
                where = f"{path.relative_to(_ROOT).as_posix()}:{number}"
                found.append((where, line))
    return tuple(found)


def _rows() -> dict[str, dict[str, object]]:
    return parse_rows(_TODO.read_text(encoding="utf-8"))


def test_the_section_and_its_entries_are_well_formed() -> None:
    text = _TODO.read_text(encoding="utf-8")
    assert _SECTION in text.splitlines(), f'claude/todo.md has no "{_SECTION}" section'
    rows = _rows()
    for ref, row in rows.items():
        assert row["status"] in _STATUSES, f"{ref}: status {row['status']!r}"
        assert row["what"], f"{ref}: says nothing of what it does"
        assert row["files"], f"{ref}: names no files"
        assert row["when"], f"{ref}: says nothing of when it can go"
        for pattern in row["files"]:
            assert any(_ROOT.glob(str(pattern))), f"{ref}: no file matches {pattern}"


def test_every_marker_has_an_entry_and_every_open_entry_a_marker() -> None:
    found = problems(_markers(), _rows())
    assert not found, "\n".join(found)


def test_a_marker_with_no_entry_is_found() -> None:
    """The guard itself: a comment naming an OT number with no entry, and a badly
    formed one, are reported; an entry with its marker is not."""
    rows = parse_rows(
        "## One-time code\n\n"
        "| Ref | What | Files | When | Status |\n"
        "|---|---|---|---|---|\n"
        "| OT-8 | converts | `native/crates/core/src/converter/` | when told | open |\n"
    )
    markers = [
        ("a.rs:1", "// ONE-TIME (OT-8): the converter"),
        ("b.py:2", "# ONE-TIME (OT-9): no entry"),
        ("c.qml:3", "// ONE-TIME (OT-8) no colon"),
    ]
    found = problems(markers, rows)
    assert any("b.py:2" in p and "OT-9" in p for p in found), found
    assert any("c.qml:3" in p for p in found), found
    assert not any("a.rs:1" in p for p in found), found
    assert problems([], rows) == ["OT-8: open but no ONE-TIME marker in the code"]
