# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""BINDING-FLOW stage 1 Help (16 S56; 05 S11): the Binding Flow Editor, the
update window and the action kinds that hold connection points have topics in
the book, every link between topics lands on a topic, and no Help text still
says "Add Action" (the row menu has Insert and Edit in Flow Editor) or "Flow
window" (the window is the Binding Flow Editor). Needs the Qt QML engine."""

from __future__ import annotations

import re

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
    bad = [
        t["id"] for t in help_book.chapter_topics("binding-flow-editor")
        if re.search(r"\b(lane|lanes|band|bands)\b", t["body"], re.I)
    ]
    assert not bad, bad
