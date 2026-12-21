# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window: a keybinds area with no commands (15 S15, D-PLUGINS-EMPTY-AREA).

Imported keybinds that bind nothing in General leave the General list empty. The list
then says "These keybinds have no commands in this area." It doesn't send the user to
the Bindings folder, which was read fine. Run it with GREMLIN_BEHAVIOUR_PROGRAM and
GREMLIN_RESOURCE_DIR naming one built program."""

from __future__ import annotations

import shutil

from .harness import Item
from .test_elite_keybinds_properties import IMPORT, combo
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    Rig,
    click_tab,
    open_real_general,
    rig,
)
from .test_plugins_window import FIXTURES

EMPTY_AREA = "These keybinds have no commands in this area."


def empty_texts(items: list[Item]) -> list[str]:
    """Every empty-state text in the window (the list's, Map to Control's, ...)."""
    return [
        str(i.get("text") or "") for i in items if i.get("name") == "emptyStateText"
    ]


def test_an_area_with_no_commands_says_so_not_check_the_folder(rig: Rig) -> None:  # noqa: F811
    # Fails on the old code: the list said "No commands found for this area. Check
    # Elite's Bindings folder below." although the folder was read fine.
    open_real_general(rig)
    folder = rig.base / "Downloads"
    folder.mkdir(exist_ok=True)
    path = folder / "NoGeneral.binds"
    # The small fixture binds Ship commands only: General, SRV and On Foot are empty.
    shutil.copyfile(FIXTURES / "Custom.4.2.binds", path)
    rig.ui.act(ELITE_WINDOW, IMPORT, path=str(path))
    rig.wait(ELITE_WINDOW, lambda i: "(imported)" in combo(i), "the imported keybinds")
    click_tab(rig, "General")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: any("this area" in t for t in empty_texts(i)),
        "the empty General list's text",
    )
    shown = empty_texts(items)
    assert EMPTY_AREA in shown, shown
    assert not any("Bindings folder" in t for t in shown), shown
