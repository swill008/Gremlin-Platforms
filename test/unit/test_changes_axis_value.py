# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Each axis action declares whether it changes the axis value it passes on
or sends (changes_axis_value): the Sensitivity window's Output now names
these as coming after it (05 S160). Every built-in plugin that takes an axis
is listed here with its answer, so a new one must be looked at.

Spec: 05 S160, S153.
"""

from __future__ import annotations

import pytest

from gremlin import plugin_manager
from gremlin.base_classes import AbstractActionData
from gremlin.types import AxisMode, InputType

# tag -> answer (Map to vJoy and Map to Logical Device: relative mode only).
EXPECTED: dict[str, bool] = {
    "axis-delta": False,
    "axis-sensitivity": True,
    "condition": False,
    "description": False,
    "dual-axis-deadzone": True,
    "map-to-logical-device": False,
    "map-to-mouse": False,
    "map-to-vjoy": False,
    "map-to-xbox": False,
    "merge-axis": True,
    "reference": False,
    "response-curve": True,
    "root": False,
    "send-osc": False,
    "split-axis": True,
}

RELATIVE = ("map-to-vjoy", "map-to-logical-device")


def _axis_plugins() -> dict[str, type[AbstractActionData]]:
    return {
        tag: cls
        for tag, cls in plugin_manager.PluginManager().repository.items()
        if cls.__module__.startswith("action_plugins.")
        and InputType.JoystickAxis in cls.input_types
    }


def test_every_axis_plugin_is_listed() -> None:
    assert sorted(_axis_plugins()) == sorted(EXPECTED)


@pytest.mark.parametrize("tag", sorted(EXPECTED))
def test_each_axis_plugin_declares_its_answer(tag: str) -> None:
    cls = _axis_plugins()[tag]
    action = cls(InputType.JoystickAxis)
    assert action.changes_axis_value() is EXPECTED[tag]


@pytest.mark.parametrize("tag", RELATIVE)
def test_relative_mode_changes_the_value(tag: str) -> None:
    action = _axis_plugins()[tag](InputType.JoystickAxis)
    action.axis_mode = AxisMode.Relative
    assert action.changes_axis_value() is True
    action.axis_mode = AxisMode.Absolute
    assert action.changes_axis_value() is False


def test_the_default_is_false() -> None:
    assert AbstractActionData.changes_axis_value.__doc__
    assert "changes_axis_value" not in vars(_axis_plugins()["description"])
