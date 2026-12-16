# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Gripe list 41 and 60: the QML of Health's right-click menu, the Trace tab's Find
box and the smallest sizes of Search and the Live Log Reader.

These read the QML source: the windows need the built program to run. Each check
fails on the code before the fix (41: the menu read what is picked in its own
onAboutToShow, which ThemedMenu's compactNow had already passed; 60: a fixed
minimum width and a Find box with no room of its own).
"""

from __future__ import annotations

import pathlib
import re

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"


def _text(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


def _block(text: str, header: str) -> str:
    """The braces block that follows `header` (first occurrence)."""
    start = text.index(header)
    depth = 0
    for i in range(text.index("{", start), len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if depth == 0:
            return text[start : i + 1]
    raise AssertionError(header)


def test_health_menu_reads_the_picked_lines_before_the_rows_are_checked() -> None:
    menu = _block(_text("DialogHealth.qml"), 'ThemedMenu {\n        id: _rowMenu')
    # ThemedMenu hides the unusable rows in its own onAboutToShow;
    # only beforeShow runs first.
    assert "beforeShow:" in menu and "_model.fixes()" in menu
    assert "onAboutToShow" not in menu


def test_trace_find_box_keeps_room_to_type() -> None:
    trace = _text("LiveLogTrace.qml")
    find = _block(trace, 'SearchBox {\n            id: _find')
    assert re.search(r"Layout\.minimumWidth:\s*_root\.findRoom", find)
    assert "neededWidth" in trace


def test_live_log_reader_minimum_follows_the_trace_bar() -> None:
    window = _text("DialogLiveLog.qml")
    assert re.search(r"minimumWidth:.*_traceTab\.neededWidth", window)
    assert "id: _traceTab" in window


def test_search_minimum_follows_its_panes() -> None:
    search = _text("DialogSearch.qml")
    assert re.search(r"minimumWidth:\s*Style\.fitWidth\(contentWidth, Screen\)", search)
    for name in (
        "_sidebar.implicitWidth",
        "_detail.implicitWidth",
        "_foldAll.implicitWidth",
    ):
        assert name in search
