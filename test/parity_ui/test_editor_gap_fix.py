# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# ruff: noqa: F811  (the base fixture is imported)

"""Device Mapping Editor gap fixes (2026-12-21, user questions 32-33; 07 S133,
S134, S155): the keys the window had before the typing gate (Ctrl+B, Ctrl+L,
Ctrl+G, Ctrl+D, Ctrl+Z, Ctrl+Y) must not run while a text field has the focus,
the Leader menu has Convert Spine and Delete Spine, and the Width / Height
link is kept with the device's view settings.
"""

from __future__ import annotations

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from . import window_tools as wt
from .harness import Ui, named
from .test_device_map_actions import listed, open_editor, run
from .test_edit_unplugged import (  # noqa: F401  (base is a fixture)
    Stick,
    base,  # noqa: F401
    card_to_show,
    make_stick,
    wait_until,
    wire_profile,
)


def start_edit(ui: Ui, title: str) -> None:
    run(ui, title, "deviceMap.mapping.edit")
    wait_until(
        "editing",
        lambda: listed(ui, title)["deviceMap.draw.rect"]["enabled"],
    )


def plane_status(ui: Ui, title: str) -> str:
    row = named(wt.rows(ui, title), "dmePlaneStatus")
    return str(row["text"]) if row else ""


def test_ctrl_b_does_nothing_while_a_chip_name_is_typed(
    program: Program, ui: Ui, base: None
) -> None:
    title = open_editor(program, ui, "Gap Keys Stick")
    start_edit(ui, title)
    assert plane_status(ui, title) == "Foreground"
    # real click: the click gives the Chips filter box the keyboard focus
    wt.click(ui, title, "poolFilterField")
    assert wt.focused(ui, title) == "poolFilterField"
    wt.typed(ui, title, "x")
    wt.key(ui, title, "Ctrl+B")
    # Typing has the keys: the plane did not change (S133).
    assert plane_status(ui, title) == "Foreground"
    assert wt.focused(ui, title) == "poolFilterField"
    # The same key with nothing being typed does switch (the gate is not a
    # block on the key).
    wt.key(ui, title, "Esc")
    assert wt.focused(ui, title) != "poolFilterField"
    wt.key(ui, title, "Ctrl+B")
    assert plane_status(ui, title) == "Background"


def test_the_leader_menu_has_convert_and_delete_spine(
    program: Program, ui: Ui, base: None
) -> None:
    title = open_editor(program, ui, "Gap Spine Stick")
    start_edit(ui, title)
    # real click: the Leader menu opens as a user opens it
    wt.click(ui, title, "Leader")
    texts = ui.popup_texts()
    assert "Convert Spine" in texts, texts
    assert "Delete Spine" in texts, texts
    # Greyed with no spine selected, as the right-click rows are.
    acts = listed(ui, title)
    assert acts["deviceMap.leader.convertSpine"]["enabled"] is False
    assert acts["deviceMap.leader.deleteSpine"]["enabled"] is False


def open_editor_for(program: Program, ui: Ui, name: str) -> tuple[str, Stick]:
    """As `open_editor`, and the stick too (its module file is read back)."""
    stick = make_stick(program, name)
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Device Mapping Editor")
    title = f"Device Mapping Editor — {stick.name}"
    wait_until("the Device Mapping Editor", lambda: title in ui.titles())
    return title, stick


def test_the_width_height_link_is_kept_with_the_view_settings(
    program: Program, ui: Ui, base: None
) -> None:
    title, stick = open_editor_for(program, ui, "Gap Link Stick")
    start_edit(ui, title)
    assert listed(ui, title)["deviceMap.property.linkSize"]["checked"] is True
    ui.call(
        "action.run",
        window=title,
        action="deviceMap.property.linkSize",
        args={"on": False},
    )
    wait_until(
        "the link is turned off",
        lambda: listed(ui, title)["deviceMap.property.linkSize"]["checked"] is False,
    )
    wait_until(
        "the link is kept in the module file",
        lambda: stick.module().get("ui", {}).get("linkSize") is False,
    )
