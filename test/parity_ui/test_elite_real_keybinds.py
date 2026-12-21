# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite Dangerous window with the user's real, full-size keybinds (422 commands).

The fake folder of test_plugins_window.py has a handful of commands; the real file
showed two faults the small one hid (2.0.7): the name column was squeezed to a few
pixels, so the key sat where the name belongs, and clicking a group heading ended the
program (the heading was deleted inside its own click handler).

The folder is a copy of native/crates/plugin_elite/tests/fixtures/real_bindings made
in the test's own temporary home. Nothing writes into the repository copy or into the
user's real Elite folder. Run it with GREMLIN_BEHAVIOUR_PROGRAM and
GREMLIN_RESOURCE_DIR naming one built program, like test_plugins_window.py."""

from __future__ import annotations

import json
import re
import shutil
import time

from . import wtools
from .harness import Item, has_text, named, texts
from .test_plugins_window import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    FIXTURES,
    ROOT,
    Rig,
    elite_ready,
    rig,
    use_folder,
)

REAL = FIXTURES / "real_bindings"
COMMANDS_JSON = ROOT / "plugins" / "elite-dangerous" / "data" / "commands.json"
HEADERS = "eliteGroupHeader"
ROWS = "eliteCommandRow"
BULLET = "\u00b7"
OPENED: list[int] = []  # one new folder per test

# The first Interface Mode rows in Custom.4.2.binds: command, key, controller bind.
EXPECTED = (
    ("UI_Up", "W", f"vJoy 1 {BULLET} Button 11"),
    ("UI_Down", "S", f"vJoy 1 {BULLET} Button 13"),
    ("UI_Left", "A", f"vJoy 1 {BULLET} Button 14"),
)


def shown_name(command_id: str) -> str:
    data = json.loads(COMMANDS_JSON.read_text(encoding="utf-8"))
    return next(c["name"] for c in data["commands"] if c["id"] == command_id)


def alive(rig: Rig) -> None:
    process = rig.program._tree.process  # noqa: SLF001 - the harness's own handle
    assert process.poll() is None, "the program ended (it crashed)"


def on_screen(rig: Rig, items: list[Item]) -> list[Item]:
    """The items fully inside the window (a click outside it is refused)."""
    g = wtools.geometry(rig.ui, ELITE_WINDOW)
    return [
        x
        for x in items
        if x.get("width", 0) > 0
        and x.get("height", 0) > 0
        and 0 <= x["x"]
        and 0 <= x["y"]
        and x["x"] + x["width"] <= g["width"]
        and x["y"] + x["height"] <= g["height"]
    ]


def headers(rig: Rig) -> list[Item]:
    items = on_screen(rig, rig.read(ELITE_WINDOW))
    return sorted((x for x in items if x.get("name") == HEADERS), key=lambda x: x["y"])


def click_headings(rig: Rig, rounds: int) -> None:
    for n in range(rounds):
        for h in headers(rig)[: 4 + n % 3]:
            # real click: a click on a heading ended the program (2.0.7)
            wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(h))
            alive(rig)


def click_tab(rig: Rig, label: str) -> None:
    rig.ui.act(ELITE_WINDOW, "plugin.eliteDangerous.tab.select", row=label)
    alive(rig)


def open_real_general(rig: Rig) -> None:
    elite_ready(rig)
    # A NEW path: Use This Folder stays disabled while the field holds the same one.
    OPENED.append(1)
    real = rig.base / f"elite-real-{len(OPENED)}" / "Bindings"
    real.mkdir(parents=True, exist_ok=True)
    for f in REAL.iterdir():
        shutil.copyfile(f, real / f.name)
    use_folder(rig, real)
    click_tab(rig, "General")
    rig.wait(ELITE_WINDOW, lambda i: has_text(i, "Interface Mode"), "the General list")


def line_of(items: list[Item], row: Item) -> list[Item]:
    """The text items on one row, left to right."""
    mid = lambda x: x["y"] + x["height"] / 2  # noqa: E731
    return sorted(
        (
            x
            for x in items
            if x.get("kind") == "text"
            and x.get("text")
            and row["y"] <= mid(x) < row["y"] + row["height"]
            and row["x"] <= x["x"] < row["x"] + row["width"]
        ),
        key=lambda x: x["x"],
    )


def test_interface_mode_rows_show_name_key_and_controller(rig: Rig) -> None:
    """S15: each row of the Interface Mode group reads name | Keyboard | Controller,
    in that order, with a name column that has real width (a 2.0.7 name column was
    8 px wide and the key took its place)."""
    open_real_general(rig)
    # The banners and Hardware box push the list below the fold: scroll it into view.
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", by=380)
    time.sleep(0.5)
    items = on_screen(rig, rig.read(ELITE_WINDOW))
    title = next(
        x
        for x in items
        if x.get("kind") == "text" and x.get("text") == "Interface Mode"
    )
    heads = headers(rig)
    head = min(heads, key=lambda h: abs(h["y"] - title["y"]))
    nxt = [h["y"] for h in heads if h["y"] > head["y"]]
    rows = sorted(
        (
            x
            for x in items
            if x.get("name") == ROWS
            and x["y"] > head["y"]
            and (not nxt or x["y"] < nxt[0])
        ),
        key=lambda x: x["y"],
    )
    assert len(rows) >= len(EXPECTED), (len(rows), texts(items))
    for row, (cid, key, controller) in zip(rows, EXPECTED, strict=False):
        line = line_of(items, row)
        cells = [str(x["text"]) for x in line]
        name = shown_name(cid)
        assert cells[:3] == [name, key, controller] or (
            name in cells
            and cells.index(name) < cells.index(key) < cells.index(controller)
        ), (cid, cells)
        name_cell = line[cells.index(name)]
        assert name_cell["width"] >= 60, f"{cid}: name column squeezed: {name_cell}"
        assert (
            name_cell["x"]
            < line[cells.index(key)]["x"]
            < line[cells.index(controller)]["x"]
        )
    # Every visible row in the group has a name cell that is wide and not just an id.
    for row in rows:
        line = line_of(items, row)
        assert line, row
        assert line[0]["width"] >= 60, f"name column squeezed: {line}"
        assert len(str(line[0]["text"])) > 3, line


def test_clicking_group_headings_across_tabs_keeps_the_program_up(rig: Rig) -> None:
    """S15: Close All, then heading clicks open and closed, all six tabs, more
    heading clicks, Open All and more: the program must still be running (2.0.7
    ended: the heading was rebuilt inside its own click handler)."""
    open_real_general(rig)
    rig.ui.act(ELITE_WINDOW, "plugin.eliteDangerous.groups.closeAll")
    time.sleep(0.5)
    alive(rig)
    click_headings(rig, 5)
    for label in ("General", "Ship", "SRV", "On Foot", "Compare", "Conflicts"):
        click_tab(rig, label)
        time.sleep(0.3)
    click_headings(rig, 5)
    click_tab(rig, "General")
    click_headings(rig, 3)
    rig.ui.act(ELITE_WINDOW, "plugin.eliteDangerous.groups.openAll")
    time.sleep(0.5)
    click_headings(rig, 3)
    alive(rig)
    assert wtools.geometry(rig.ui, ELITE_WINDOW)["width"] > 0


def test_conflicts_tab_has_the_sentence_and_card_parts(rig: Rig) -> None:
    """15 S34: the Conflicts tab opens with one sentence ("N keys do two things at the same
    moment. Pressing one does both." / "No key does ...") and the grey note; the first
    card has the key chip, the situation, Keep Both, and per command a Go to link and a
    Change button. Failed on the old build: no sentence, no key chip, one row of buttons."""
    open_real_general(rig)
    click_tab(rig, "Conflicts")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteConflictsSummary") is not None,
        "the Conflicts sentence",
    )
    summary = str(named(items, "eliteConflictsSummary")["text"])
    assert re.fullmatch(
        r"(\d+ keys do|1 key does) two things at the same moment\. Pressing one does both\."
        r"|No key does two things at the same moment\.",
        summary,
    ), summary
    note = str(named(items, "eliteConflictsNote")["text"])
    assert "are normal in Elite and are not listed" in note, note
    if summary.startswith("No key"):
        return
    for name in (
        "eliteConflictKey_0",
        "eliteConflictContext_0",
        "eliteConflictKeep_0",
        "eliteConflictGoA_0",
        "eliteConflictGoB_0",
        "eliteConflictChangeA_0",
        "eliteConflictChangeB_0",
    ):
        assert named(items, name) is not None, (name, texts(items))
    assert str(named(items, "eliteConflictChangeA_0")["text"]).startswith("Change "), items
