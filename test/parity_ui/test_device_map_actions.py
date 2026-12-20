# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# ruff: noqa: F811  (the base fixture is imported)

"""The Device Mapping Editor's actions through `action.list` / `action.run`
(13 S118-S125; to-do 214, agent B4MAP): the window declares its commands once
(qml/rig_commands.js `actions`) and its own actions (the File, Edit, View
menus), a greyed one answers why, a click-free run does what the menu item
does, a destructive one asks (S123), and a drag that sets a value has an
action with the value (S125, `deviceMap.chip.move`).

They need the batch build (the calls are new), so on the old program every
`action.list` here is an unknown call: that is why each test fails on old code.
"""

from __future__ import annotations

from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from .harness import Ui
from .test_edit_unplugged import (  # noqa: F401  (base is a fixture)
    base,  # noqa: F401
    card_to_show,
    make_stick,
    wait_until,
    wire_profile,
)


def open_editor(program: Program, ui: Ui, name: str) -> str:
    stick = make_stick(program, name)
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Device Mapping Editor")
    title = f"Device Mapping Editor — {stick.name}"
    wait_until("the Device Mapping Editor", lambda: title in ui.titles())
    return title


def run(ui: Ui, title: str, action: str, **more: bool) -> dict[str, Any]:
    return ui.call("action.run", window=title, action=action, **more)


def listed(ui: Ui, title: str) -> dict[str, dict[str, Any]]:
    answer = ui.call("action.list", window=title)
    return {a["id"]: a for a in answer["actions"]}


def test_the_editor_lists_its_commands_and_window_actions(
    program: Program, ui: Ui, base: None
) -> None:
    title = open_editor(program, ui, "Act Map Stick")
    acts = listed(ui, title)
    for want in (
        "deviceMap.draw.rect",  # from rig_commands.js
        "deviceMap.edit.cut",
        "deviceMap.bringToFront",
        "deviceMap.mapping.edit",  # the window's own
        "deviceMap.layout.reset",
        "deviceMap.view.zoomIn",
        "deviceMap.chip.move",  # a drag that sets a value (S125)
    ):
        assert want in acts, (want, sorted(acts))
    # the ids are the pattern of S120 and the reset is declared destructive
    assert acts["deviceMap.layout.reset"]["destructive"] is True
    assert acts["deviceMap.chip.move"]["args"][0]["name"] == "row"


def test_a_greyed_command_says_why_and_runs_after_edit_starts(
    program: Program, ui: Ui, base: None
) -> None:
    title = open_editor(program, ui, "Act Map Stick 2")
    acts = listed(ui, title)
    assert acts["deviceMap.draw.rect"]["enabled"] is False
    assert "Edit Mapping" in acts["deviceMap.draw.rect"]["reason"]
    refused = run(ui, title, "deviceMap.draw.rect")
    assert refused["ran"] is False
    ran = run(ui, title, "deviceMap.mapping.edit")
    assert ran["ran"] is True
    wait_until(
        "the draw tool can be picked",
        lambda: listed(ui, title)["deviceMap.draw.rect"]["enabled"],
    )
    assert run(ui, title, "deviceMap.draw.rect")["ran"] is True
    assert run(ui, title, "deviceMap.stopDrawing")["ran"] is True


def test_reset_layout_asks_unless_confirmed(
    program: Program, ui: Ui, base: None
) -> None:
    title = open_editor(program, ui, "Act Map Stick 3")
    run(ui, title, "deviceMap.mapping.edit")
    wait_until(
        "editing",
        lambda: listed(ui, title)["deviceMap.layout.reset"]["enabled"],
    )
    asked = run(ui, title, "deviceMap.layout.reset")
    assert asked["ran"] is True
    assert asked["asked"] == "Reset the layout?"
    run(ui, title, "message.cancel")
    done = run(ui, title, "deviceMap.layout.reset", confirm=True)
    assert done["ran"] is True
    assert "asked" not in done
