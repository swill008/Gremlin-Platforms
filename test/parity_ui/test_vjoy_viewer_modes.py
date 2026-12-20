# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The vJoy Viewer follows the active mode (03 S154-S157, to-do 211,
VIEWER-COMPLAINT), through the program's own window calls.

The Test Stick claims buttons 1, 2 and 5. Default: button 1 sends to vJoy 1
button 1; button 5 is a Change Mode, Temporary, to Combat. Combat (a child of
Default): button 2 sends to vJoy 1 button 2. Before the batch the viewer showed
each input's first target in every mode, had no row for the Change Mode and no
header mode; each test below fails on that build.
"""

from __future__ import annotations

import uuid
from collections.abc import Iterator
from pathlib import Path

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK,
    STICK_ID,
    Program,
)

from . import pack_helpers as ph
from .harness import Item, Ui, named, texts

TITLE = "vJoy Viewer"
MODES = (("Default", ""), ("Combat", "Default"))
DASH = "\u2014"


def _uid(text: str) -> str:
    return str(uuid.uuid5(uuid.NAMESPACE_DNS, f"vjoy-viewer-modes-{text}"))


def _profile() -> str:
    """The wires above: two Map to vJoy (profile_xml) and one Change Mode."""
    text = ph.profile_xml([(1, "Default", "vjoy", 1), (2, "Combat", "vjoy", 2)], MODES)
    root, leaf = _uid("root5"), _uid("leaf5")
    change_input = (
        f"<input><device-id>{STICK_ID}</device-id><input-type>button</input-type>"
        f"<mode>Default</mode><input-id>5</input-id><action-configuration>"
        f"<root-action>{root}</root-action><behavior>button</behavior>"
        "</action-configuration></input>"
    )
    change_actions = (
        f'<action id="{root}" type="root"><actions><action-id>{leaf}</action-id>'
        "</actions></action>"
        f'<action id="{leaf}" type="change-mode">'
        '<property type="string"><name>change-type</name><value>Temporary</value>'
        '</property><target-mode><property type="string"><name>name</name>'
        "<value>Combat</value></property></target-mode>"
        '<property type="activation-mode"><name>activation-mode</name>'
        "<value>both</value></property></action>"
    )
    return text.replace("</inputs>", change_input + "</inputs>", 1).replace(
        "</library>", change_actions + "</library>", 1
    )


@pytest.fixture
def viewer(program: Program, ui: Ui) -> Iterator[None]:
    ph.write_if_changed(
        ph.modules(program) / STICK / "module.json", ph.stick_module_text([1, 2, 5])
    )
    path: Path = program.home / "profiles" / "viewer_modes.xml"
    path.parent.mkdir(exist_ok=True)
    path.write_text(_profile(), encoding="utf-8")
    program.call("profile.load", path=str(path))
    program.call("run.start")
    ui.open("tools.vjoyViewer", TITLE)
    ui.wait_for(TITLE, item="vjoyViewerChip")
    yield
    ui.close_all()
    program.call("run.stop")


def _chips(items: list[Item]) -> list[tuple[str, str]]:
    """(left, right) text of each chip, in the order the card shows them."""
    lefts = [i["text"] for i in items if i.get("name") == "chipLeftText"]
    rights = [i["text"] for i in items if i.get("name") == "chipRightText"]
    return list(zip(lefts, rights, strict=True))


@pytest.mark.usefixtures("viewer")
def test_the_card_names_the_mode_and_dims_a_row_that_sends_only_in_another(
    ui: Ui,
) -> None:
    """S154: the header says "Mode: Default"; button 1 (named Trigger) reads "1";
    button 2 sends only in Combat, so
    its chip stays with "—"; S155: button 5's chip reads "5 | Combat"."""
    items = ui.read(TITLE)
    assert named(items, "vjoyViewerModeBadge") is not None
    assert any("Mode: Default" in t for t in texts(items)), texts(items)
    chips = dict(_chips(items))
    assert chips.get("Trigger") == "1", chips
    assert chips.get("2") == DASH, chips
    assert chips.get("5") == "Combat", chips


@pytest.mark.usefixtures("viewer")
def test_holding_the_change_mode_button_changes_the_rows(
    program: Program, ui: Ui
) -> None:
    """S154: while button 5 holds Combat, button 2's chip reads "2" (its
    Combat target) and button 1 keeps "1" (inherited from Default); after the
    release the rows go back."""
    program.send("button", 5, True)
    try:
        ui.wait_for(TITLE, text="Mode: Combat (held)")
        chips = dict(_chips(ui.read(TITLE)))
        assert chips.get("2") == "2", chips
        assert chips.get("Trigger") == "1", chips
    finally:
        program.send("button", 5, False)
    ui.wait_for(TITLE, text="Mode: Default")
    chips = dict(_chips(ui.read(TITLE)))
    assert chips.get("2") == DASH, chips
