# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""A Condition action's Rust editor (`ConditionModel`) over a real
ConditionData and a minimal binding model, for tests; and the plain-map form
of recorded events that the editors' `updateFromUserInput` takes."""

from __future__ import annotations

from types import SimpleNamespace
from typing import Any, cast

from PySide6 import QtCore

from gremlin.types import InputType

_KEEP: list[object] = []


class Binding(QtCore.QObject):
    """The binding model as the editor reads it."""

    behaviorChanged = QtCore.Signal()  # noqa: N815 - Qt's name

    def __init__(self, behavior: InputType = InputType.JoystickButton) -> None:
        super().__init__()
        self.behavior_type = behavior
        self.root_action = None
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


def make(
    data: Any = None,  # noqa: ANN401
    behavior: InputType = InputType.JoystickButton,
    parent: QtCore.QObject | None = None,
) -> Any:  # noqa: ANN401
    """The Rust editor of a Condition action's data (new when none is given)."""
    import action_plugins.condition as cond_mod
    from action_plugins.condition import model as cond_model
    from gremlin.ui.action_model import SequenceIndex

    data = cond_mod.create(behavior) if data is None else data
    owner = parent if parent is not None else QtCore.QObject()
    _KEEP.append(owner)
    binding = Binding(behavior)
    _KEEP.append(binding)
    index = SequenceIndex(None, None, 0)
    return cond_model.model(data, cast(Any, binding), index, index, owner)


def plain(events: list) -> list[dict]:
    """Recorded events as plain maps (`InputListenerModel.plain`)."""
    from gremlin.ui.util import InputListenerModel

    listener = InputListenerModel()
    _KEEP.append(listener)
    return cast("list[dict]", listener.plain(events))
