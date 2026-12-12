# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Merge Axis and Dual Axis Deadzone Rust editors
(Gremlin.Backend, native/crates/ui source action_editor_models/group_b.rs)
made over an action's data and a small stand-in for the binding model.

`editor(data, library=...)` gives the editor (a RustEditor: properties, slots
and signals read like the old Python model's). `Binding` records the
binding-model calls an instance switch makes."""

from __future__ import annotations

import importlib
from types import SimpleNamespace
from typing import Any

from PySide6 import QtCore

from gremlin.types import InputType
from gremlin.ui.action_model import SequenceIndex

_KEEP: list[object] = []


class Binding(QtCore.QObject):
    """The binding model as an axis pair editor uses it."""

    behaviorChanged = QtCore.Signal()  # noqa: N815 - Qt's name
    rootActionChanged = QtCore.Signal()  # noqa: N815 - Qt's name

    def __init__(self, library: Any = None, item: Any = None) -> None:  # noqa: ANN401
        super().__init__()
        self.behavior_type = InputType.JoystickAxis
        self.root_action = None
        self.calls: list[str] = []
        self.input_item_binding = SimpleNamespace(input_item=item, library=library)
        self.rootActionChanged.connect(lambda: self.calls.append("rootActionChanged"))

    def append_action(self, action: Any, seq: Any) -> None:  # noqa: ANN401
        self.calls.append(f"append_action:{seq.index}")

    def remove_action(self, seq: Any) -> None:  # noqa: ANN401
        self.calls.append(f"remove_action:{seq.index}")


def editor(data: Any, library: Any = None, item: Any = None) -> Any:  # noqa: ANN401
    """The Rust editor of Merge Axis or Dual Axis Deadzone data."""
    folder = data.tag.replace("-", "_")
    make = importlib.import_module(f"action_plugins.{folder}.model").model
    owner = QtCore.QObject()
    binding = Binding(library, item)
    index = SequenceIndex(None, None, 0)
    made = make(data, binding, index, index, owner)
    _KEEP.extend([owner, binding])
    return made
