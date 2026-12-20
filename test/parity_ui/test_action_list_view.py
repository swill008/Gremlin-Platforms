# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The viewer, diagnostics, search, history, Help, update, What's New, About and
Plugins windows declare their actions in the one action list (13 S118-S127,
to-do 214; batch B7 VIEW). Each window is opened by its menu command and
`action.list` must name the ids its buttons carry. A window with no control that
acts (Device Information) declares none.

Fails on the old code: `action.list` did not exist, so every call is an error.
"""

from __future__ import annotations

import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from .harness import Ui

# (menu command, window title, ids the window must list)
WINDOWS = [
    (
        "tools.history",
        "History",
        ["history.refresh", "history.clear", "history.select"],
    ),
    (
        "tools.health",
        "Health",
        ["health.lookIn", "health.check", "health.undo", "message.ok"],
    ),
    (
        "tools.search",
        "Search",
        ["search.listen", "search.matchCase", "search.open", "search.undo"],
    ),
    ("help.updates", "Check for Updates", ["update.close", "update.updateNow"]),
    ("help.whatsNew", "What's New", ["whatsNew.checkForUpdates", "whatsNew.toggle"]),
    ("help.about", "About", ["about.openRepository", "about.openUpstream"]),
    ("help.diagnostics", "Save Diagnostics", ["diagnostics.save", "diagnostics.close"]),
    ("help.guide", "Help", ["help.close", "help.expandAll", "help.topic.show"]),
    ("tools.vjoyViewer", "vJoy Viewer", ["viewer.axesOverTime"]),
]


@pytest.mark.parametrize(("command", "title", "ids"), WINDOWS)
def test_window_lists_its_actions(
    program: Program, ui: Ui, command: str, title: str, ids: list[str]
) -> None:
    ui.open(command, title)
    listed = program.call("action.list", window=title)
    names = {a["id"] for a in listed["actions"]}
    missing = [i for i in ids if i not in names]
    assert not missing, f"{title} does not list {missing}"


def test_history_refresh_runs_with_no_click(program: Program, ui: Ui) -> None:
    ui.open("tools.history", "History")
    answer = program.call("action.run", window="History", action="history.refresh")
    assert answer["ran"] is True


def test_a_disabled_action_says_why(program: Program, ui: Ui) -> None:
    ui.open("tools.history", "History")
    listed = program.call("action.list", window="History")
    record = next(a for a in listed["actions"] if a["id"] == "history.restoreBefore")
    assert record["enabled"] is False
    assert record["reason"]
