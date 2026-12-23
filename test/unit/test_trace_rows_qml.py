# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Trace tab's Memory and Qt categories rows in LiveLogTrace.qml (01 S219): the
tips,
the QML actions and the one-name-per-row rule. Reads the QML source; the rows' look is
checked by test/parity_ui/test_trace_tab.py."""

from __future__ import annotations

import pathlib

QML = pathlib.Path(__file__).resolve().parents[2] / "qml" / "LiveLogTrace.qml"


def _source() -> str:
    return QML.read_text(encoding="utf-8")


def test_the_two_rows_have_their_tips() -> None:
    src = _source()
    assert "What the program's memory does at each window, page and tray change" in src
    assert "Qt's own memory and speed lines, written to qt.log" in src


def test_the_qt_categories_tip_says_when_qt_logging_rules_overrides_the_ticks() -> None:
    src = _source()
    assert (
        "QT_LOGGING_RULES is set outside the program and overrides these ticks" in src
    )
    assert "_root.view.qtRulesOutside" in src


def test_each_row_kind_ticks_through_its_own_view_call() -> None:
    src = _source()
    for kind, call in (
        ("memory", "setMemoryAll(on)"),
        ("memory-part", "setMemory(controlKind, on)"),
        ("qt-categories", "setQtCategoriesAll(on)"),
        ("qt-category", "setQtCategory(controlKind, on)"),
    ):
        assert f'rowKind === "{kind}"\n' in src or f'rowKind === "{kind}")' in src
        assert f"_root.view.{call}" in src, kind


def test_a_qt_category_has_its_own_action_name() -> None:
    """The Memory part and the Memory row would both be "Memory" to
    liveLog.trace.tick."""
    assert '"Qt categories / " + rowText' in _source()
