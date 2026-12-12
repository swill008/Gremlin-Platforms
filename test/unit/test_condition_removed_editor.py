# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A removed Joystick condition's editor stops following device names (05 S140;
it kept emitting and logging for unplugged sticks after the condition left)."""

from __future__ import annotations

from collections.abc import Iterator
from types import SimpleNamespace

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

import action_plugins.condition as cond_mod
import action_plugins.condition.model as cm
from action_plugins.condition.condition import JoystickCondition
from gremlin.signal import signal
from gremlin.types import InputType
from gremlin.ui.action_model import SequenceIndex

_APP = qt_app.app()


class _Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


@pytest.fixture
def editor() -> Iterator[tuple[cm.ConditionModel, list[str]]]:
    data = cond_mod.create(InputType.JoystickButton)
    data.conditions = [JoystickCondition(), JoystickCondition()]
    parent = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    model = cm.model(data, _Binding(), index, index, parent)
    seen: list[str] = []
    for n, editor in enumerate(model.conditions):
        editor.statesChanged.connect(lambda *a, n=n: seen.append(f"editor {n}"))
    yield model, seen
    shiboken6.delete(parent)  # its editors leave the program's signal


def test_names_reach_every_listed_joystick_editor(
    editor: tuple[cm.ConditionModel, list[str]],
) -> None:
    _model, seen = editor
    signal.deviceNamesChanged.emit()
    assert seen == ["editor 0", "editor 1"]


def test_a_removed_condition_editor_stops_following_names(
    editor: tuple[cm.ConditionModel, list[str]],
) -> None:
    model, seen = editor
    model.removeCondition(0)
    signal.deviceNamesChanged.emit()
    assert seen == ["editor 1"]
