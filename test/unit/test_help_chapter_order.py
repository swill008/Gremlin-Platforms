# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Tools chapter keeps its 43 topics in reading order after its Live Log Reader
topics moved to qml/help/tools_live_log.js (a pure move, D-SPLIT-HELP-TOOLS). The
ids below were read from tools.js before the split: the same order means the same
book. Needs the Qt QML engine (help_book)."""

from __future__ import annotations

from PySide6 import QtCore

from test.unit import help_book

_TOOLS_IDS = [
    "tools-viewers", "tools-calibration", "tools-device-information", "tools-auto-mapping-tool",
    "tools-hidhide", "tools-hidhide-timing", "tools-hidhide-reset", "tools-drivers",
    "tools-drivers-vjoy-devices", "tools-drivers-vjoy-update", "tools-drivers-hidhide-update", "tools-input-tester",
    "tools-input-tester-rows", "tools-input-tester-logs", "tools-history", "tools-history-compare",
    "tools-history-restore", "tools-history-clear", "tools-search", "tools-search-results",
    "tools-search-fix", "tools-health", "tools-screen-saver-mode", "tools-screen-saver-wake-pc",
    "tools-screen-saver-keep-off", "tools-screen-saver-awake", "tools-live-log", "tools-live",
    "tools-input-monitor", "tools-trace", "tools-trace-lines", "tools-trace-rows",
    "tools-trace-osc", "tools-red-debug-mode", "tools-tech-hidhide", "tools-q-identical-sticks",
    "tools-q-game-sees-both", "tools-q-older-version", "tools-q-undo-auto-mapping-tool", "tools-q-clear-history",
    "tools-q-red-frame", "tools-q-axis-off", "tools-q-screen-stays-on",
]


def test_tools_topics_keep_their_order_after_the_split(qapp: QtCore.QCoreApplication) -> None:
    _, topics = help_book.load()
    ids = [t["id"] for t in topics if t["chapterId"] == "tools"]
    assert ids == _TOOLS_IDS

