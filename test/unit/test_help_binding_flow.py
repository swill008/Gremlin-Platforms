# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""BINDING-FLOW stage 1 Help (16 S56; 05 S11): the Binding Flow Editor, the
update window and the action kinds that hold connection points have topics in
the book, every link between topics lands on a topic, and no Help text still
says "Add Action" (the row menu has Insert and Edit in Flow Editor) or "Flow
window" (the window is the Binding Flow Editor). Needs the Qt QML engine."""

from __future__ import annotations

import re
from pathlib import Path

from PySide6 import QtCore

from test.unit import help_book

_NEW_CHAPTERS = {"binding-flow-editor", "flow-action-kinds", "update-files"}

_EDITOR_TOPICS = {
    "binding-flow-editor-about", "binding-flow-editor-window", "binding-flow-editor-setup",
    "binding-flow-editor-start-binding", "binding-flow-editor-connections",
    "binding-flow-editor-share-box", "binding-flow-editor-box-settings",
    "binding-flow-editor-control-box", "binding-flow-editor-loops", "binding-flow-editor-lanes",
    "binding-flow-editor-show-mode", "binding-flow-editor-move-and-tidy", "binding-flow-editor-frames", "binding-flow-editor-running",
    "binding-flow-editor-live",
    "binding-flow-editor-undo", "binding-flow-editor-library-panel", "binding-flow-editor-small-path",
}

_UPDATE_TOPICS = {
    "update-files-window", "update-files-convert", "update-files-kept-by-hand",
    "update-files-clean-up", "update-files-not-now",
}

# Wait is new; the other ten are the kinds whose forms lost their lists (05 S191).
_KIND_TOPICS = {
    "device-bindings-actions-wait", "device-bindings-actions-condition",
    "device-bindings-actions-tempo", "device-bindings-actions-double-tap",
    "device-bindings-actions-split-axis", "device-bindings-actions-axis-delta",
    "device-bindings-actions-dual-axis-deadzone", "device-bindings-actions-merge-axis",
    "device-bindings-actions-chain", "device-bindings-actions-smart-toggle",
    "device-bindings-actions-hat-as-buttons",
}


def _ids() -> set[str]:
    return {t["id"] for t in help_book.load()[1]}


def test_new_chapters_are_in_the_index(qapp: QtCore.QCoreApplication) -> None:
    chapter_ids = {c["id"] for c in help_book.load()[0]}
    assert _NEW_CHAPTERS <= chapter_ids


def test_every_new_topic_is_in_the_book(qapp: QtCore.QCoreApplication) -> None:
    missing = (_EDITOR_TOPICS | _UPDATE_TOPICS | _KIND_TOPICS) - _ids()
    assert not missing, sorted(missing)
    editor = {t["id"] for t in help_book.chapter_topics("binding-flow-editor")}
    assert _EDITOR_TOPICS <= editor
    assert _UPDATE_TOPICS <= {t["id"] for t in help_book.chapter_topics("update-files")}
    assert _KIND_TOPICS <= {t["id"] for t in help_book.chapter_topics("flow-action-kinds")}


def test_the_reference_topic_is_gone(qapp: QtCore.QCoreApplication) -> None:
    assert "device-bindings-actions-reference" not in _ids()


def test_every_topic_link_lands_on_a_topic(qapp: QtCore.QCoreApplication) -> None:
    ids = _ids()
    broken: list[str] = []
    for topic in help_book.load()[1]:
        for target in topic["related"]:
            if target not in ids:
                broken.append(f"{topic['id']} related -> {target}")
        for target in re.findall(r'href="topic:([^"]+)"', topic["body"]):
            if target not in ids:
                broken.append(f"{topic['id']} link -> {target}")
    assert not broken, broken


def test_no_help_text_says_add_action_or_flow_window(qapp: QtCore.QCoreApplication) -> None:
    text = help_book.book_text()
    # "Add Action Menu" is the Options group's own name and stays (16 S135).
    stale = re.findall(r"Add Action(?! Menu)", text)
    assert not stale, f"{len(stale)} Help lines still say Add Action"
    assert not re.search(r"flow window", text, re.IGNORECASE)


def test_wait_topic_never_loops_a_box_into_itself(qapp: QtCore.QCoreApplication) -> None:
    """16 S7: a box can't connect to itself, so a loop goes back through the Wait box to an
    earlier box; the Wait topic must not say it can loop to itself."""
    topic = next(t for t in help_book.load()[1] if t["id"] == "device-bindings-actions-wait")
    assert "Wait box itself" not in topic["body"]
    assert "back through the Wait box" in topic["body"]


def test_the_chart_help_has_no_lane_or_band_wording(qapp: QtCore.QCoreApplication) -> None:
    # The map has no bands (user, 2026-12-24): Help says "map", "row" and "mode".
    # The two layouts named Bands by Mode and Bands by Device (the user, 2026-12-25, answer 63 a) are
    # the only use of the word.
    allowed = re.compile(r"Bands by (Mode|Device)")
    bad = [
        t["id"] for t in help_book.chapter_topics("binding-flow-editor")
        if re.search(r"\b(lane|lanes|band|bands)\b", allowed.sub("", t["body"]), re.I)
    ]
    assert not bad, bad


_MENU_BAR = Path(__file__).resolve().parents[2] / "qml" / "FlowMenuBar.qml"

# Menu rows the table names by a summary, not one by one, and where that is said.
_SUMMED = {
    "All Modes": "a row of Show Only a Mode, in the topic Show only one mode",
    "Distribute Across": "every Align and Distribute command",
    "Distribute Down": "every Align and Distribute command",
}

_NAMED = re.compile(r'\s+(?:text|title): "([^"]+)"$')
_HINT = re.compile(r'\s+hint: "([^"]+)"$')


def _key_after(block: list[str], n: int) -> str:
    """The key of the row named on line n, or "" when it has none."""
    for line in block[n + 1:]:
        if line.rstrip().endswith(("{", "}")):
            return ""
        if hint := _HINT.match(line):
            return hint.group(1)
    return ""


def _menu_rows() -> dict[str, list[tuple[str, str]]]:
    """Each menu of the editor's menu bar: its rows and submenus that have a
    fixed name, with their keys."""
    lines = _MENU_BAR.read_text(encoding="utf-8").splitlines()
    menus: dict[str, list[tuple[str, str]]] = {}
    start = 0
    while "    ThemedMenu {" in lines[start:]:
        first = lines.index("    ThemedMenu {", start)
        end = lines.index("    }", first)
        block = lines[first + 1:end]
        # The first name is the menu's title; the rest are its rows and submenus.
        heads = [(n, m.group(1)) for n, line in enumerate(block)
                 if (m := _NAMED.match(line))]
        menus[heads[0][1]] = [(name, _key_after(block, n)) for n, name in heads[1:]]
        start = end
    # The Leader menu's rows are made by flow_leader_menu.js (the one builder of the menu bar's
    # menu and the right-click menu), in its order, with the keys of its two format rows.
    builder = (_MENU_BAR.parent / "flow_leader_menu.js").read_text(encoding="utf-8")
    menus["Leader"] = [
        (name, "Ctrl+Alt+C" if name == "Copy Format" else "Ctrl+Alt+V" if name == "Paste Format" else "")
        for name in re.findall(
            r'\b(?:M\.action|M\.pick|M\.submenu|styleRow|pickShape|endRow)\("([^"]+)"', builder)
    ]
    return menus


def test_the_menu_table_names_every_menu_row(qapp: QtCore.QCoreApplication) -> None:
    """16 S58-S60: the topic "Menus, keys and the status bar" names every row and
    submenu of the editor's menus, with its key. Fails on the old table, which had
    no Save as Flow..., no guide, grid or snap rows in View and no Frame in Insert."""
    topic = next(t for t in help_book.load()[1]
                 if t["id"] == "binding-flow-editor-window")
    menus = _menu_rows()
    # Leader (to-do 272, L5) between Arrange and Options; Options (16 S347, G10) before Help.
    assert set(menus) == {"File", "Edit", "View", "Insert", "Arrange", "Leader", "Options", "Help"}
    missing: list[str] = []
    for menu, rows in menus.items():
        row = r"<tr><td><b>" + re.escape(menu) + r"</b></td><td>(.*?)</td></tr>"
        cell = re.search(row, topic["body"])
        assert cell, f"the table has no row for the {menu} menu"
        for name, key in rows:
            want = f"<b>{name}</b>" + (f" ({key})" if key else "")
            if name not in _SUMMED and want not in cell.group(1):
                missing.append(f"{menu}: {want}")
    assert not missing, missing


def test_the_help_names_resizing_reset_size_and_the_gate_leaders(
    qapp: QtCore.QCoreApplication,
) -> None:
    """16 S372-S374, S72, S376 (D-16-GATES-RESIZE, D-16-GATES-LEADERS): a topic says how to
    resize, names Reset Size and Reset All Sizes, and the gates topic says the gates' leaders
    are leaders (a cut one stops the path). Fails on the old Help, which called the gates
    read-only."""
    topics = {t["id"]: t["body"] for t in help_book.chapter_topics("binding-flow-editor")}
    resize = topics["binding-flow-editor-resize"]
    assert "Reset Size" in resize and "Reset All Sizes" in resize and "small squares" in resize
    gates = topics["binding-flow-editor-lanes"]
    assert "leaders like any other" in gates and "cut leader stops there" in gates
    assert "read-only" not in gates
