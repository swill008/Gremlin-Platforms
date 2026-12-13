# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The packaging allow-lists in tools/package/ must cover what the program uses.

Pure file checks, no build. The lists drive tools/package_native.py
(claude/plans/rust-port-packaging.md, decisions 4a and 5a).
"""

from __future__ import annotations

import ast
import json
import pathlib
import re
import sys
from collections.abc import Callable

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_LISTS = _ROOT / "tools" / "package"
_SCRIPT = _ROOT / "tools" / "package_native.py"
_SCRIPTING = _ROOT / "native" / "crates" / "scripting"

_QML_IMPORT = re.compile(r"^\s*import\s+([A-Za-z_][\w.]*)", re.MULTILINE)
_RUST_IMPORT_CALL = re.compile(r"\.import\(\s*\"([A-Za-z_][\w.]*)\"")
# Python source embedded in a Rust string: "import os as _os, sys as _sys".
_EMBEDDED_IMPORT = re.compile(r"^import\s+([\w., ]+?)\s*$", re.MULTILINE)


def _rows(name: str) -> list[list[str]]:
    rows = []
    for line in (_LISTS / name).read_text(encoding="utf-8").splitlines():
        text = line.split("#", 1)[0].strip()
        if text:
            rows.append(text.split())
    return rows


def _stdlib_names() -> set[str]:
    return {r[0] for r in _rows("python_stdlib.txt") if r[0] != "pyd"}


def _pyd_names() -> set[str]:
    return {r[1] for r in _rows("python_stdlib.txt") if r[0] == "pyd"}


def _qt_modules() -> set[str]:
    return {r[1] for r in _rows("qt_keep.txt") if r[0] == "qml"}


def _top(name: str) -> str:
    return name.split(".", 1)[0]


def _available(name: str) -> bool:
    """True when `name` needs no line: built into python313.dll or listed."""
    return (
        name in sys.builtin_module_names
        or name in _stdlib_names()
        or name in _pyd_names()
    )


def _script_api_stdlib() -> set[str]:
    """Stdlib modules scripts reached through `from gremlin.user_script import *`."""
    api = json.loads(
        (_ROOT / "test" / "golden_files" / "script_api.json").read_text(
            encoding="utf-8"
        )
    )
    key = next(k for k in api if "incidental star-import names" in k)
    # `trace` is gremlin's own module (gremlin/trace.py, now deleted), not the
    # stdlib one the name collides with; the golden file still lists it.
    own = {"trace"}
    return {n for n in api[key] if n in sys.stdlib_module_names and n not in own}


def _host_imports() -> set[str]:
    """Stdlib modules the script host's own Python code imports."""
    found: set[str] = set()
    for rs in (_SCRIPTING / "src").glob("*.rs"):
        text = rs.read_text(encoding="utf-8")
        found.update(_RUST_IMPORT_CALL.findall(text))
        for match in _EMBEDDED_IMPORT.finditer(text):
            for part in match.group(1).split(","):
                found.add(part.split(" as ")[0].strip())
    for py in (_SCRIPTING / "src").rglob("*.py"):
        for node in ast.walk(ast.parse(py.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Import):
                found.update(a.name for a in node.names)
            elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
                found.add(node.module)
    return {_top(n) for n in found} & set(sys.stdlib_module_names)


def _fixture_imports() -> set[str]:
    found: set[str] = set()
    for py in (_SCRIPTING / "tests" / "fixtures").glob("*.py"):
        for node in ast.walk(ast.parse(py.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Import):
                found.update(_top(a.name) for a in node.names)
            elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
                found.add(_top(node.module))
    return found & set(sys.stdlib_module_names)


def test_every_qml_import_is_kept() -> None:
    keep = _qt_modules()
    needed: dict[str, str] = {}
    for qml in (_ROOT / "qml").rglob("*.qml"):
        for module in _QML_IMPORT.findall(qml.read_text(encoding="utf-8")):
            if not module.startswith("Gremlin."):
                needed.setdefault(module, qml.name)
    missing = {m: f for m, f in needed.items() if m not in keep}
    assert not missing, f"qml/ imports modules qt_keep.txt drops: {missing}"


def test_qt_keep_names_known_kinds() -> None:
    kinds = {r[0] for r in _rows("qt_keep.txt")}
    assert kinds == {"plugin", "qml"}
    assert {r[1] for r in _rows("qt_keep.txt") if r[0] == "plugin"} >= {"platforms"}


def test_qt_keep_drops_the_trim_candidates() -> None:
    keep = _qt_modules()
    for dropped in (
        "QtQuick.Controls.Fusion",
        "QtQuick.Controls.Imagine",
        "QtQuick.Controls.Material",
        "QtQuick.Controls.FluentWinUI3",
        "QtQuick.Controls.Windows",
    ):
        assert dropped not in keep


@pytest.mark.parametrize(
    ("source", "names", "may_be_empty"),
    [
        ("script API", _script_api_stdlib, False),
        ("script host", _host_imports, False),
        ("host test fixtures", _fixture_imports, True),  # they import only gremlin.*
    ],
)
def test_script_needs_are_in_python_stdlib(
    source: str, names: Callable[[], set[str]], may_be_empty: bool
) -> None:
    needed = names()
    assert needed or may_be_empty, f"no stdlib imports found for {source}"
    missing = sorted(n for n in needed if not _available(n))
    assert not missing, f"{source} needs {missing}; add them to python_stdlib.txt"


def test_python_stdlib_lines_are_well_formed() -> None:
    for row in _rows("python_stdlib.txt"):
        if row[0] == "pyd":
            assert len(row) >= 2
            assert all(d.endswith(".dll") for d in row[2:])
        else:
            assert len(row) == 1, row


def test_required_files_names_the_pth_and_its_two_lines() -> None:
    rows = [
        line.split("#", 1)[0].strip()
        for line in (_LISTS / "required_files.txt")
        .read_text(encoding="utf-8")
        .splitlines()
    ]
    rows = [r for r in rows if r]
    assert "file python313._pth" in rows
    assert [r for r in rows if r.startswith("pth ")] == [
        "pth python313.zip",
        "pth DLLs",
    ]
    for need in (
        "exe gremlin_platforms.exe",
        "exe Gremlin Device Helper.exe",
        "exe gremlin-ctl.exe",
        "dll python313.dll",
        "file python313.zip",
        "dir DLLs",
        "file qt.conf",
        "dir qt",
    ):
        assert need in rows, need


def test_package_native_has_no_hard_coded_list() -> None:
    tree = ast.parse(_SCRIPT.read_text(encoding="utf-8"))
    for node in tree.body:
        if isinstance(node, ast.Assign | ast.AnnAssign):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            names = {t.id for t in targets if isinstance(t, ast.Name)}
            assert not names & {"REQUIRED", "STDLIB_ALLOW", "PYD_ALLOW", "QT_KEEP"}, (
                names
            )
    # The lists are read from tools/package/.
    text = _SCRIPT.read_text(encoding="utf-8")
    for name in ("python_stdlib.txt", "qt_keep.txt", "required_files.txt"):
        assert name in text, name


def test_package_native_pth_matches_required_files() -> None:
    sys.path.insert(0, str(_ROOT / "tools"))
    try:
        import package_native  # type: ignore[import-not-found]
    finally:
        sys.path.remove(str(_ROOT / "tools"))
    assert package_native.pth_lines() == ["python313.zip", "DLLs"]
    assert "python313._pth" in package_native.required()
    assert package_native.stdlib_allow() == _stdlib_names()
    assert set(package_native.pyd_allow()) == _pyd_names()
