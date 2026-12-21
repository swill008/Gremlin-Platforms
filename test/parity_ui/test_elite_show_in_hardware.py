# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""15 S43: the Elite window's Missing devices box has a Show in Hardware button per
device Elite did not find. It closes the Details popup and scrolls the page to that
device's row in the Hardware section (HardwareSection.highlightRow marks it).

The same action is declared for the control API
(`plugin.eliteDangerous.missing.showInHardware`, argument `row`, choices from the
box's not-found list).

What the program exposes: the button (objectName eliteShowInHardware_<n>),
the open popup (`window.list` names `eliteMissingPopup` while it is open), the
Hardware rows (eliteHardwareRow_<n>, with geometry) and `action.list` / `action.run`.
The highlight is an unnamed Rectangle inside the row, and `window.read` gives rows
no colour, so the highlight itself cannot be read; these tests assert the popup
closing and the row being on screen.

Old build: the button did not exist (added in aa889ccc1). Run it with
GREMLIN_BEHAVIOUR_PROGRAM and GREMLIN_RESOURCE_DIR naming one built program."""

from __future__ import annotations

from typing import Any

from . import wtools
from .harness import Item, named, texts
from .test_plugins_window import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    Rig,
    elite_ready,
    rig,
    use_folder_with_log,
    wait_until,
)

# A device the fixture's keybinds use that is not plugged in on the test PC: the Missing
# devices box offers it as a card (the log's own device is not used, so has no button).
DEVICE = "vJoy"
ACTION = "plugin.eliteDangerous.missing.showInHardware"
POPUP = "eliteMissingPopup"
BUTTON = "eliteShowInHardware_0"


def open_details(rig: Rig) -> None:
    """Elite pointed at a new folder whose log says DEVICE is missing, Details open."""
    elite_ready(rig)
    use_folder_with_log(rig, f"Missing devices: {DEVICE}\n")
    rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteMissingDetails") is not None,
        "the Details button",
    )
    rig.ui.act(ELITE_WINDOW, "plugin.eliteDangerous.missing.details")
    rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteNotFoundText_0") is not None,
        "the not-found line (the Details list shows one row per device)",
    )


def hardware_row(items: list[Item]) -> Item:
    rows = [
        x
        for x in items
        if str(x.get("name", "")).startswith("eliteHardwareRow_")
        and str(x.get("text", "")).startswith(DEVICE)
    ]
    assert rows, texts(items)
    # Show in Hardware lands the row it names about 80 dp below the top: the nearest one.
    return min(rows, key=lambda x: abs(x["y"] - 80))


def popup_closed(rig: Rig) -> bool:
    return POPUP not in rig.ui.titles()


def assert_row_on_screen(rig: Rig) -> None:
    items = rig.read(ELITE_WINDOW)
    row = hardware_row(items)
    g = wtools.geometry(rig.ui, ELITE_WINDOW)
    assert row["visible"] and row["height"] > 0, row
    assert 0 <= row["y"] and row["y"] + row["height"] <= g["height"], (row, g)
    assert named(items, "eliteMissingDetails") is not None


def test_show_in_hardware_button_closes_details_and_shows_the_row(rig: Rig) -> None:
    """15 S43: pressing Show in Hardware closes Details and the device's
    Hardware row is on screen. Failed on the old build: no button."""
    open_details(rig)
    items = rig.read(ELITE_WINDOW)
    button = named(items, BUTTON)
    assert button is not None, texts(items)
    assert button["text"] == "Show in Hardware", button
    # real click: the button itself is tested (its sibling test uses action.run)
    rig.ui.press(ELITE_WINDOW, BUTTON)
    wait_until("the Details popup to close", lambda: popup_closed(rig))
    assert_row_on_screen(rig)


def test_show_in_hardware_through_the_control_api(rig: Rig) -> None:
    """15 S43: `action.list` names the action with the not-found devices as its
    row choices, and `action.run` does what the button does."""
    open_details(rig)
    rows: list[dict[str, Any]] = rig.program.call("action.list", window=ELITE_WINDOW)[
        "actions"
    ]
    action = next((a for a in rows if a["id"] == ACTION), None)
    assert action is not None, [a["id"] for a in rows]
    assert action["text"] == "Show in Hardware", action
    (arg,) = action["args"]
    assert arg["name"] == "row" and arg["type"] == "choice", arg
    # A vJoy of the current check is named by its exact Hardware row; the log's bare name stays.
    assert DEVICE in arg["choices"], arg
    assert all(str(c).startswith(DEVICE) for c in arg["choices"]), arg
    answer = rig.program.call(
        "action.run", window=ELITE_WINDOW, action=ACTION, args={"row": DEVICE}
    )
    assert answer == {"ran": True}, answer
    wait_until("the Details popup to close", lambda: popup_closed(rig))
    assert_row_on_screen(rig)
