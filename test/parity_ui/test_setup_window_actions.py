# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Options, Screen Saver Mode, Manage Modes and setup windows declare
their actions (13 S118-S127, to-do 214, batch B6 SET). These drive the real
path: `action.list` on the window, then `action.run` with no click, and read
the answer a person would see. They need the build that has `action.list` /
`action.run`; on older code `need` fails the test at the first call.

Nothing here reaches the real PC: no driver, HidHide or restart action is run.
"""

from __future__ import annotations

import pathlib
from collections.abc import Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from .harness import Ui


@pytest.fixture
def ui(tmp_path: pathlib.Path) -> Iterator[Ui]:
    program = Program(tmp_path / "home")
    try:
        try:
            program.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield Ui(program)
    finally:
        program.stop()


def _ids(ui: Ui, window: str) -> dict[str, dict]:
    listed = ui.call("action.list", window=window)
    return {a["id"]: a for a in listed["actions"]}


def test_options_lists_and_shows_a_section(ui: Ui) -> None:
    actions = _ids(ui, "Options")
    assert {"options.showSection", "options.showPage", "options.history"} <= set(
        actions
    )
    sections = actions["options.showSection"]["args"][0]["choices"]
    assert sections, "the Options window lists its sections as choices"
    answer = ui.call(
        "action.run",
        window="Options",
        action="options.showSection",
        args={"section": sections[-1]},
    )
    assert answer["ran"] is True
    # A section that does not exist is refused by the declared choices.
    refused = ui.call(
        "action.run",
        window="Options",
        action="options.showSection",
        args={"section": "No such section"},
    )
    assert refused["ran"] is False
    assert "No section" in refused["reason"]


def test_screen_saver_switch_is_an_action(ui: Ui) -> None:
    actions = _ids(ui, "Screen Saver Mode")
    for wanted in (
        "screenSaver.enable",
        "screenSaver.test",
        "screenSaver.devices.refresh",
        "screenSaver.showTab",
        "screenSaver.wake.select",
    ):
        assert wanted in actions, wanted
    ui.call(
        "action.run",
        window="Screen Saver Mode",
        action="screenSaver.enable",
        args={"on": True},
    )
    assert _ids(ui, "Screen Saver Mode")["screenSaver.enable"]["checked"] is True
    ui.call(
        "action.run",
        window="Screen Saver Mode",
        action="screenSaver.enable",
        args={"on": False},
    )
    assert _ids(ui, "Screen Saver Mode")["screenSaver.enable"]["checked"] is False


def test_manage_modes_add_and_confirmed_delete(ui: Ui) -> None:
    actions = _ids(ui, "Manage Modes")
    assert {"modes.add", "modes.rename", "modes.delete", "modes.undo"} <= set(actions)
    added = ui.call(
        "action.run",
        window="Manage Modes",
        action="modes.add",
        args={"name": "Action Test Mode"},
    )
    assert added["ran"] is True
    # `confirm: true` answers the delete question Yes in the same step.
    done = ui.call(
        "action.run",
        window="Manage Modes",
        action="modes.delete",
        args={"row": "Action Test Mode"},
        confirm=True,
    )
    assert done["ran"] is True
    gone = ui.call(
        "action.run",
        window="Manage Modes",
        action="modes.delete",
        args={"row": "Action Test Mode"},
    )
    assert gone["ran"] is False


def test_hidhide_and_drivers_list_without_running_anything(ui: Ui) -> None:
    hid = _ids(ui, "HidHide")
    assert {"hidhide.control", "hidhide.cloak", "hidhide.resetDevices"} <= set(hid)
    drivers = _ids(ui, "Drivers")
    assert {"drivers.apply", "drivers.vjoy.add", "drivers.restartNow"} <= set(drivers)
    # A disabled action says why, instead of doing anything.
    refused = ui.call(
        "action.run",
        window="Drivers",
        action="drivers.restartNow",
    )
    assert refused["ran"] is False
    assert refused["reason"]
    # Restarting Windows is destructive: the API run needs confirm: true (the run is
    # refused without it). Old code: not destructive, so confirm: true was bad_args.
    assert drivers["drivers.restartNow"]["destructive"] is True
    confirmed = ui.call(
        "action.run",
        window="Drivers",
        action="drivers.restartNow",
        confirm=True,
    )
    assert confirmed["ran"] is False  # no restart is needed here, so nothing runs
