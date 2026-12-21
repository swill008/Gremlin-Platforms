# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, Conflicts and Accepted tabs (15 S34): Keep Both is remembered.

Keep Both on a pair moves it to the Accepted tab (green "Accepted: you keep both" and a
blue Undo), Conflicts and its tab count only the open pairs, the choice survives closing
and reopening the window, Undo sends the pair back, and the same through `action.run`
(`conflict.keepBoth` / `conflict.undoKeep`). Run it with GREMLIN_BEHAVIOUR_PROGRAM and
GREMLIN_RESOURCE_DIR naming one built program, like test_elite_real_keybinds.py. The old
build only hid the pair for the session: no Accepted tab, no Undo, nothing remembered."""

from __future__ import annotations

import re
from typing import Any

from . import wtools
from .harness import Item, named
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    Rig,
    alive,
    open_real_general,
    rig,
)
from .test_plugins_window import open_plugin_window, wait_until

KEEP = "plugin.eliteDangerous.conflict.keepBoth"
UNDO = "plugin.eliteDangerous.conflict.undoKeep"


def tab_count(rig: Rig, label: str) -> int:
    """The number after a tab's name ("Conflicts  11"); 0 when none is shown."""
    for x in rig.read(ELITE_WINDOW):
        text = str(x.get("text", ""))
        if x.get("kind") != "text" and text.startswith(label) and x.get("visible", True):
            m = re.fullmatch(rf"{label}\s*(\d*)", text)
            if m:
                return int(m.group(1) or 0)
    raise AssertionError(f"no {label} tab")


def open_tab(rig: Rig, label: str, ready: str) -> list[Item]:
    # By name: with the counts shown, seven tabs are wider than a small window's tab bar.
    rig.ui.press(ELITE_WINDOW, "eliteAcceptedTab" if label == "Accepted" else "eliteConflictsTab")
    return rig.wait(ELITE_WINDOW, lambda i: named(i, ready) is not None, f"the {label} tab")


def open_conflicts(rig: Rig) -> list[Item]:
    return open_tab(rig, "Conflicts", "eliteConflictsSummary")


def conflicts_ready(rig: Rig) -> int:
    if ELITE_WINDOW not in rig.ui.titles():
        open_real_general(rig)  # once: a second open of the same copy shows no General list
    wait_until("the conflicts to load", lambda: tab_count(rig, "Conflicts") > 1)
    return tab_count(rig, "Conflicts")


def forget_all(rig: Rig) -> None:
    """Undo whatever an earlier test left accepted (the settings file is the rig's)."""
    while tab_count(rig, "Accepted") > 0:
        before = tab_count(rig, "Accepted")
        open_tab(rig, "Accepted", "eliteConflictsSummary")
        rig.ui.press(ELITE_WINDOW, "eliteConflictUndo_0")
        wait_until("one pair back", lambda: tab_count(rig, "Accepted") < before)


def assert_accepted_tab(rig: Rig, count: int) -> list[Item]:
    items = open_tab(rig, "Accepted", "eliteConflictsSummary")
    assert tab_count(rig, "Accepted") == count
    summary = str(named(items, "eliteConflictsSummary")["text"])
    want = (
        "No pairs kept."
        if count == 0
        else "1 pair you chose to keep. Undo sends it back to Conflicts."
        if count == 1
        else f"{count} pairs you chose to keep. Undo sends it back to Conflicts."
    )
    assert summary == want, summary
    if count:
        assert (
            str(named(items, "eliteConflictsNote")["text"])
            == "A pair comes back to Conflicts by itself if either of its binds changes."
        )
        assert named(items, "eliteConflictAccepted_0")["text"] == "Accepted: you keep both"
        assert named(items, "eliteConflictUndo_0")["text"] == "Undo"
        assert named(items, "eliteConflictGoA_0") is not None
        assert not (named(items, "eliteConflictChangeA_0") or {}).get("visible", False)
        assert not (named(items, "eliteConflictKeep_0") or {}).get("visible", False)
    return items


def test_keep_both_moves_the_pair_to_accepted_and_undo_brings_it_back(rig: Rig) -> None:
    start = conflicts_ready(rig)
    forget_all(rig)
    assert tab_count(rig, "Accepted") == 0
    items = open_conflicts(rig)
    assert "Accepted" not in str(named(items, "eliteConflictsSummary")["text"])
    rig.ui.press(ELITE_WINDOW, "eliteConflictKeep_0")
    wait_until("the pair to leave Conflicts", lambda: tab_count(rig, "Conflicts") == start - 1)
    assert_accepted_tab(rig, 1)
    # Undo: back in Conflicts, Accepted empty again.
    rig.ui.press(ELITE_WINDOW, "eliteConflictUndo_0")
    wait_until("the pair to come back", lambda: tab_count(rig, "Accepted") == 0)
    assert_accepted_tab(rig, 0)
    open_conflicts(rig)
    assert tab_count(rig, "Conflicts") == start
    alive(rig)


def test_an_accepted_pair_is_remembered_after_the_window_is_reopened(rig: Rig) -> None:
    start = conflicts_ready(rig)
    forget_all(rig)
    open_conflicts(rig)
    rig.ui.press(ELITE_WINDOW, "eliteConflictKeep_0")
    wait_until("the pair to be kept", lambda: tab_count(rig, "Accepted") == 1)
    rig.ui.close(ELITE_WINDOW)
    wait_until("the window closed", lambda: ELITE_WINDOW not in rig.ui.titles())
    open_plugin_window(rig, "elite-dangerous", ELITE_WINDOW)
    wait_until("the conflicts to load", lambda: tab_count(rig, "Conflicts") > 1)
    assert tab_count(rig, "Accepted") == 1
    assert tab_count(rig, "Conflicts") == start - 1
    assert_accepted_tab(rig, 1)
    forget_all(rig)


def test_keep_both_and_undo_through_the_control_api(rig: Rig) -> None:
    start = conflicts_ready(rig)
    forget_all(rig)
    rows: list[dict[str, Any]] = rig.program.call("action.list", window=ELITE_WINDOW)["actions"]
    keep = next(a for a in rows if a["id"] == KEEP)
    undo = next(a for a in rows if a["id"] == UNDO)
    names = keep["args"][0]["choices"]
    assert len(names) == start, (len(names), start)
    assert undo["args"][0]["choices"] == [], undo
    first = names[0]
    answer = rig.program.call("action.run", window=ELITE_WINDOW, action=KEEP, args={"row": first})
    assert answer == {"ran": True}, answer
    wait_until("the pair to be kept", lambda: tab_count(rig, "Accepted") == 1)
    assert tab_count(rig, "Conflicts") == start - 1
    rows = rig.program.call("action.list", window=ELITE_WINDOW)["actions"]
    keep = next(a for a in rows if a["id"] == KEEP)
    undo = next(a for a in rows if a["id"] == UNDO)
    assert first not in keep["args"][0]["choices"]
    assert undo["args"][0]["choices"] == [first], undo
    answer = rig.program.call("action.run", window=ELITE_WINDOW, action=UNDO, args={"row": first})
    assert answer == {"ran": True}, answer
    wait_until("the pair to come back", lambda: tab_count(rig, "Accepted") == 0)
    assert tab_count(rig, "Conflicts") == start
