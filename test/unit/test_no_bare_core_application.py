# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""No test file makes a plain QCoreApplication: it would stay for the whole
pytest process and crash the Rust windows' tests that need a
QGuiApplication (clipboard, QtQuick). Tests call test/qt_app.py's app().
Code inside a string (a script a test runs in its own process) is not seen.
"""

from __future__ import annotations

import ast
from pathlib import Path

_TEST = Path(__file__).resolve().parents[1]


def _bare_calls(path: Path) -> list[int]:
    tree = ast.parse(path.read_text(encoding="utf-8"))
    found = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Call):
            func = node.func
            is_attr = isinstance(func, ast.Attribute)
            name = func.attr if is_attr else getattr(func, "id", "")
            if name == "QCoreApplication":
                found.append(node.lineno)
    return found


def test_no_test_file_makes_a_bare_qcoreapplication() -> None:
    bad = {
        str(p.relative_to(_TEST)): lines
        for p in sorted(_TEST.rglob("*.py"))
        if "fixtures" not in p.parts
        # Generators run by hand in their own process (never inside pytest).
        if "golden_files" not in p.parts
        if p.name != "qt_app.py" and (lines := _bare_calls(p))
    }
    assert not bad, f"use qt_app.app() instead of QCoreApplication(...): {bad}"


def test_the_helper_makes_a_gui_application() -> None:
    import qt_app  # pyright: ignore[reportMissingImports]  (test/)
    from PySide6 import QtWidgets

    # A QApplication: QML charts (QtCharts) need one.
    assert isinstance(qt_app.app(), QtWidgets.QApplication)
