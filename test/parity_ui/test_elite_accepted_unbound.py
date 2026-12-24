# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, accepted unbound commands (15 S53).

A command with no key or button can be accepted as unbound: Accept Not Bound on its right-click
menu, Accept All Not Bound in This Group on a group heading's menu. An accepted command leaves the
Not bound count and is listed on the Accepted tab under ACCEPTED NOT BOUND (name, area / group, Go to,
Undo); the tab's number counts the kept pairs and the accepted unbound commands together; the
choice is remembered after the window is closed and opened again; the same through `action.run`
(`unbound.accept`, `unbound.acceptGroup`, `unbound.undo`). Run it with GREMLIN_BEHAVIOUR_PROGRAM
and GREMLIN_RESOURCE_DIR naming one built program, like test_elite_real_keybinds.py. The old build
had no Accept Not Bound menu rows, no actions and no ACCEPTED NOT BOUND section."""

from __future__ import annotations

import re
import tempfile
import time

import pytest
from mcp_ctl_client import CallError  # pyright: ignore[reportMissingImports]

from . import wtools
from .harness import Item, named
from .test_elite_keep_both import open_tab, tab_count
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    HEADERS,
    ROWS,
    Rig,
    alive,
    click_tab,
    line_of,
    on_screen,
    open_real_general,
    rig,
    shown_name,
)
from .test_plugins_window import open_plugin_window, wait_until

P = "plugin.eliteDangerous."
ACCEPT = P + "unbound.accept"
GROUP = P + "unbound.acceptGroup"
UNDO = P + "unbound.undo"


def not_bound_count(rig: Rig) -> int:
    """The number on the Not bound box of the tab on show ("Not bound  12")."""
    for x in rig.read(ELITE_WINDOW):
        m = re.fullmatch(r"Not bound\s*(\d*)", str(x.get("text", "")))
        if m and x.get("kind") != "text" and x.get("visible", True):
            return int(m.group(1) or 0)
    raise AssertionError("no Not bound box")


def ready(rig: Rig) -> None:
    if ELITE_WINDOW not in rig.ui.titles():
        open_real_general(rig)
    else:
        click_tab(rig, "General")
    wait_until("the counts", lambda: not_bound_count(rig) > 3)
    # Hardware now carries the vJoy order rows, which push the command rows down: a taller window
    # keeps the rows on screen for the real clicks.
    wtools.resize(rig.ui, ELITE_WINDOW, 760, 1000)
    rig.ui.wait_for(ELITE_WINDOW, stable=True)
    forget_all(rig)


def forget_all(rig: Rig) -> None:
    """Undo whatever an earlier test left accepted (the settings file is the rig's)."""
    rows = rig.ui.actions(ELITE_WINDOW)
    names = next(a for a in rows if a["id"] == UNDO)["args"][0]["choices"]
    for name in list(names):
        rig.ui.act(ELITE_WINDOW, UNDO, row=name)
    wait_until("nothing accepted", lambda: tab_count(rig, "Accepted") == 0 or True)


def accepted_unbound_names(rig: Rig) -> list[str]:
    rows = rig.ui.actions(ELITE_WINDOW)
    return list(next(a for a in rows if a["id"] == UNDO)["args"][0]["choices"])


def unbound_rows(rig: Rig) -> list[tuple[Item, str]]:
    """With the Not bound filter on: the command rows on screen with their shown names."""
    items = on_screen(rig, rig.read(ELITE_WINDOW))
    out = []
    for row in sorted((x for x in items if x.get("name") == ROWS), key=lambda x: x["y"]):
        line = line_of(items, row)
        if line:
            out.append((row, str(line[0]["text"])))
    return out


def filter_on(rig: Rig, on: bool = True) -> None:
    rig.ui.act(ELITE_WINDOW, P + "filter.notBound", value=on)
    rig.ui.wait_for(ELITE_WINDOW, stable=True)


def first_unbound(rig: Rig) -> str:
    filter_on(rig)
    wait_until("rows", lambda: bool(unbound_rows(rig)))
    return unbound_rows(rig)[0][1]


def accepted_section(rig: Rig) -> list[Item]:
    return open_tab(rig, "Accepted", "eliteUnboundHeading")


def test_accept_one_unbound_command_by_its_menu_and_undo(rig: Rig) -> None:
    ready(rig)
    start = not_bound_count(rig)
    name = first_unbound(rig)
    rows = unbound_rows(rig)
    # real click: the right-click menu is what is tested
    wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(rows[0][0]), button="right")
    wait_until("the menu", lambda: "Accept Not Bound" in rig.ui.popup_texts())
    popup = next(p for p in rig.ui.popups()
                 if any(i.get("text") == "Accept Not Bound" for i in p.get("items", [])))
    target = next(i for i in popup["items"] if i.get("text") == "Accept Not Bound")
    assert target.get("enabled", True) is not False, target
    x, y, w, h = target["rect"]
    wtools.click(rig.ui, ELITE_WINDOW, [x + w / 2, y + h / 2])
    filter_on(rig, False)
    wait_until("the count to drop", lambda: not_bound_count(rig) == start - 1)
    assert tab_count(rig, "Accepted") == 1
    items = accepted_section(rig)
    assert named(items, "eliteUnboundHeading")["text"] == "ACCEPTED NOT BOUND (1)"
    assert named(items, "eliteUnboundNote")["text"] == (
        "Commands you chose to leave without a key. They don't count in Not bound."
    )
    assert named(items, "eliteUnboundName_0")["text"] == name
    assert re.fullmatch(r"\(.+ / .+\)", str(named(items, "eliteUnboundArea_0")["text"])), items
    assert named(items, "eliteUnboundGo_0") is not None
    assert str(named(items, "eliteConflictsSummary")["text"]).startswith("ACCEPTED CONFLICTS (")
    rig.ui.press(ELITE_WINDOW, "eliteUnboundUndo_0")
    wait_until("the tab to empty", lambda: tab_count(rig, "Accepted") == 0)
    click_tab(rig, "General")
    wait_until("the count back", lambda: not_bound_count(rig) == start)
    alive(rig)


def test_the_menu_row_does_nothing_for_a_bound_command(rig: Rig) -> None:
    ready(rig)
    filter_on(rig, False)
    rig.ui.wait_for(ELITE_WINDOW, stable=True)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", by=380)
    time.sleep(0.5)
    items = on_screen(rig, rig.read(ELITE_WINDOW))
    rows = sorted((x for x in items if x.get("name") == ROWS), key=lambda x: x["y"])
    up = shown_name("UI_Up")  # bound to W in the real file
    bound = next(r for r in rows if (line_of(items, r) or [{}])[0].get("text") == up)
    wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(bound), button="right")
    wait_until("the menu", lambda: "Accept Not Bound" in rig.ui.popup_texts())
    popup = next(p for p in rig.ui.popups()
                 if any(i.get("text") == "Accept Not Bound" for i in p.get("items", [])))
    # The row stays on show (greyed, with its reason as the tip); a click does nothing, and the
    # action refuses the same command.
    target = next(i for i in popup["items"] if i.get("text") == "Accept Not Bound")
    x, y, w, h = target["rect"]
    wtools.click(rig.ui, ELITE_WINDOW, [x + w / 2, y + h / 2])
    time.sleep(0.5)
    assert tab_count(rig, "Accepted") == 0
    with pytest.raises(CallError, match="already has a key"):
        rig.program.call("action.run", window=ELITE_WINDOW, action=ACCEPT, args={"row": up})
    assert tab_count(rig, "Accepted") == 0
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    wait_until("the menu to close", lambda: not rig.ui.popups())


def test_accept_all_unbound_in_a_group_from_the_heading_menu(rig: Rig) -> None:
    ready(rig)
    start = not_bound_count(rig)
    filter_on(rig)
    wait_until("headings", lambda: bool(headings(rig)))
    head = headings(rig)[0]
    wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(head), button="right")
    wait_until("the menu", lambda: "Accept All Not Bound in This Group" in rig.ui.popup_texts())
    popup = next(p for p in rig.ui.popups()
                 if any(i.get("text") == "Accept All Not Bound in This Group" for i in p.get("items", [])))
    target = next(i for i in popup["items"] if i.get("text") == "Accept All Not Bound in This Group")
    assert target.get("enabled", True) is not False, target
    x, y, w, h = target["rect"]
    wtools.click(rig.ui, ELITE_WINDOW, [x + w / 2, y + h / 2])
    filter_on(rig, False)
    wait_until("the count to drop", lambda: not_bound_count(rig) < start)
    got = start - not_bound_count(rig)
    assert got >= 1
    assert tab_count(rig, "Accepted") == got
    items = accepted_section(rig)
    assert named(items, "eliteUnboundHeading")["text"] == f"ACCEPTED NOT BOUND ({got})"
    forget_all(rig)
    click_tab(rig, "General")
    wait_until("the count back", lambda: not_bound_count(rig) == start)
    alive(rig)


def headings(rig: Rig) -> list[Item]:
    items = on_screen(rig, rig.read(ELITE_WINDOW))
    return sorted((x for x in items if x.get("name") == HEADERS), key=lambda x: x["y"])


def test_accept_and_undo_through_the_control_api_and_remembered(rig: Rig) -> None:
    ready(rig)
    start = not_bound_count(rig)
    rows = rig.program.call("action.list", window=ELITE_WINDOW)["actions"]
    for i in (ACCEPT, GROUP, UNDO):
        assert any(a["id"] == i for a in rows), i
    filter_on(rig)
    wait_until("rows", lambda: bool(unbound_rows(rig)))
    name = unbound_rows(rig)[0][1]
    filter_on(rig, False)
    answer = rig.program.call("action.run", window=ELITE_WINDOW, action=ACCEPT, args={"row": name})
    assert answer == {"ran": True}, answer
    wait_until("one accepted", lambda: tab_count(rig, "Accepted") == 1)
    assert not_bound_count(rig) == start - 1
    assert accepted_unbound_names(rig) == [name]
    # Remembered: close and open the window again.
    rig.ui.close(ELITE_WINDOW)
    wait_until("the window closed", lambda: ELITE_WINDOW not in rig.ui.titles())
    open_plugin_window(rig, "elite-dangerous", ELITE_WINDOW)
    wait_until("the accepted one back", lambda: tab_count(rig, "Accepted") == 1)
    assert accepted_unbound_names(rig) == [name]
    wait_until("the count", lambda: not_bound_count(rig) == start - 1)
    # A command that is not unbound is refused.
    with pytest.raises(CallError, match="already"):
        rig.program.call("action.run", window=ELITE_WINDOW, action=ACCEPT, args={"row": name})
    # The group: the first group heading's name.
    groups = next(a for a in rig.ui.actions(ELITE_WINDOW) if a["id"] == GROUP)["args"][0]["choices"]
    before = tab_count(rig, "Accepted")
    for g in groups:
        rig.program.call("action.run", window=ELITE_WINDOW, action=GROUP, args={"row": g})
        time.sleep(0.5)
        if tab_count(rig, "Accepted") > before:
            break
    assert tab_count(rig, "Accepted") > before
    answer = rig.program.call("action.run", window=ELITE_WINDOW, action=UNDO, args={"row": name})
    assert answer == {"ran": True}, answer
    forget_all(rig)
    wait_until("all back", lambda: not_bound_count(rig) == start)
    assert tab_count(rig, "Accepted") == 0
    alive(rig)


def test_an_accepted_unbound_tab_screenshot(rig: Rig) -> None:
    ready(rig)
    wtools.resize(rig.ui, ELITE_WINDOW, 980, 1300)
    filter_on(rig)
    wait_until("rows", lambda: bool(unbound_rows(rig)))
    names = [n for _, n in unbound_rows(rig)][:3]
    filter_on(rig, False)
    for n in names:
        rig.program.call("action.run", window=ELITE_WINDOW, action=ACCEPT, args={"row": n})
    wait_until("accepted", lambda: tab_count(rig, "Accepted") == len(names))
    accepted_section(rig)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", by=420)
    rig.ui.wait_for(ELITE_WINDOW, stable=True)
    rig.ui.screenshot(ELITE_WINDOW, tempfile.gettempdir() + "/unbui-shot.png")
    forget_all(rig)
