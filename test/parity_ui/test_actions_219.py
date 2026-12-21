# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""To-do 219 / 216 gap closing (13 S119-S123, S129): dialogs and rows that had only
a click now have declared actions. Each test fails on a build without them
(the action is not listed: not_found)."""

from __future__ import annotations

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from . import wtools
from .harness import Ui
from .test_edit_unplugged import (  # noqa: F401 - pytest fixture and helpers
    SETUP,
    base,
    card_to_show,
    make_stick,
    open_setup,
    wire_profile,
)


def _ids(ui: Ui, title: str) -> dict[str, bool]:
    return {a["id"]: bool(a["enabled"]) for a in ui.actions(title)}


def test_an_axis_row_in_sensitivity_is_picked_by_an_action(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Pick Axis Stick", ticked={"axes": [1, 2]})
    wire_profile(program, stick, [1])
    card_to_show(ui, program, stick)
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Sensitivity…", "Module")
    title = f"Sensitivity — {stick.name}"
    items = wtools.wait(
        ui, title,
        lambda r: any(str(i["name"]).startswith("sensitivityAxis_") for i in r),
        "the axes",
    )  # fmt: skip
    axes = [i for i in items if str(i["name"]).startswith("sensitivityAxis_")]
    assert _ids(ui, title).get("sensitivity.axis.pick") is True
    key = str(axes[-1]["name"]).split("sensitivityAxis_", 1)[1]
    ui.act(title, "sensitivity.axis.pick", row=key)
    ui.act(title, "sensitivity.cancel")


def test_module_file_box_closes_by_an_action(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Close Box Stick", ticked={"axes": [1]})
    wire_profile(program, stick, [1])
    card_to_show(ui, program, stick)
    open_setup(ui, program, stick)
    assert _ids(ui, SETUP)["moduleSetup.moduleFile.close"] is False
    ui.act(SETUP, "moduleSetup.moduleFile")
    assert _ids(ui, SETUP)["moduleSetup.moduleFile.close"] is True
    ui.act(SETUP, "moduleSetup.moduleFile.close")
    assert _ids(ui, SETUP)["moduleSetup.moduleFile.close"] is False
    ui.act(SETUP, "moduleSetup.cancel")
