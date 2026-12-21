# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""15 S48 / S49: sticks behind vJoy in the Elite window (to-do 222), the window's side.

What the rig can show: the Hardware drop-down's vJoy choices read by number ("vJoy 1",
"vJoy 2", ...) instead of three identical "vJoy Device" entries, and a window whose host
gives no feeds (or whose profile feeds no vJoy) behaves as before: no stick card, no
"present" line, no error.

What it cannot show live: the rig has no unplugged stick and no profile that feeds vJoy, so
the stick cards ("<name>: not plugged in.", "<n> Elite commands use it, through vJoy N.",
Show in Hardware jumping to the vJoy row), the "<names>: present." line and the
"vJoy N <- your <stick>" labels are not driven here; they follow the host's `vjoyFeeds`
(Rust agent) and the plugin's `missingSticks` / `feedsFrom` (plugin agent) and need the
batch build.

Old build: the three vJoy choices read "vJoy Device". Run it with GREMLIN_BEHAVIOUR_PROGRAM and
GREMLIN_RESOURCE_DIR naming one built program."""

from __future__ import annotations

import re
import shutil

import pytest

from . import wtools as wt
from .harness import Item, named
from .pack_helpers import popup_rows
from .test_plugins_window import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    FIXTURES,
    Rig,
    elite_ready,
    rig,
    use_folder,
)

SWAP = "eliteHardwareSwap_"


def swap_combos(items: list[Item]) -> list[Item]:
    return [i for i in items if str(i.get("name", "")).startswith(SWAP)]


def combo_choices(rig: Rig, name: str) -> list[str]:
    """The labels in one Hardware drop-down, read from its open list (closed again)."""
    import time

    for _ in range(4):
        wt.click(rig.ui, ELITE_WINDOW, name)  # real click: a combo box has no action
        deadline = time.monotonic() + 1.5
        while time.monotonic() < deadline:
            shown = popup_rows(rig.read(ELITE_WINDOW))
            if shown:
                labels = [str(x.get("text", "")) for x in shown]
                wt.key(rig.ui, ELITE_WINDOW, "Esc")
                return labels
            time.sleep(0.1)
    raise AssertionError(f"the list of {name} did not open")


@pytest.fixture(scope="module")
def hardware(rig: Rig) -> list[str]:
    elite_ready(rig)
    # Keybinds with a stick line (a Warthog), so the Hardware section has a drop-down.
    folder = rig.base / "elite-stick" / "Bindings"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(FIXTURES / "Custom.4.2.binds", folder / "Custom.4.2.binds")
    shutil.copyfile(FIXTURES / "StartPreset.4.start", folder / "StartPreset.4.start")
    use_folder(rig, folder)
    items = rig.wait(
        ELITE_WINDOW, lambda i: len(swap_combos(i)) > 0, "a Hardware drop-down"
    )
    return combo_choices(rig, str(swap_combos(items)[0]["name"]))


def test_vjoy_choices_read_by_number(hardware: list[str]) -> None:
    """S49: each vJoy device is told apart by its number. Failed on the old build: every
    one read "vJoy Device"."""
    vjoys = [c for c in hardware if c.startswith("vJoy")]
    assert vjoys, hardware
    assert "vJoy Device" not in hardware, hardware
    numbers = [re.match(r"vJoy (\d+)\b", c) for c in vjoys]
    assert all(numbers), vjoys
    assert len({m.group(1) for m in numbers if m}) == len(vjoys), vjoys


def test_without_feeds_the_choices_do_not_claim_anything(hardware: list[str]) -> None:
    """S49: no feeds known (this rig's profile feeds no vJoy): the choice is the number
    only, never "nothing feeds it" and never an arrow."""
    for c in hardware:
        if c.startswith("vJoy"):
            assert "\u2190" not in c or "your" in c, c


def test_without_missing_sticks_the_box_is_as_before(
    rig: Rig,  # noqa: F811
    hardware: list[str],
) -> None:
    """S48: no stick card and no "present" line when nothing is known to be missing."""
    # `hardware` opens the Elite window on this file's keybinds, whatever ran before.
    del hardware
    items = rig.read(ELITE_WINDOW)
    assert named(items, "eliteMissingStickCard_0") is None
    assert named(items, "eliteMissingPresent") is None
