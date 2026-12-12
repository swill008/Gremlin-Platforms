# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Keyboard's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
    List,
)

from PySide6 import QtCore

from gremlin import keyboard
from gremlin.types import Event
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class MapToKeyboardModel(ActionModel):
    # Signal emitted when the description variable's content changes
    changed = QtCore.Signal()

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile(
                "core_plugins:map_to_keyboard/MapToKeyboardAction.qml"
            ).fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    @QtCore.Property(str, notify=changed)
    def keyCombination(self) -> str:
        return " + ".join([key.name for key in self._data.keys])

    @QtCore.Slot(list)
    def updateInputs(self, data: List[Event]) -> None:
        """Receives the events corresponding to mouse button presses.

        We only expect to receive a single button press and thus store the
        button identifier.

        Args:
            data: list of mouse button presses to store
        """
        # Esc held: the listener sends no inputs; keep the current keys.
        if not data:
            return
        # Sort keys such that modifiers are first
        all_keys = [keyboard.key_from_code(*evt.identifier) for evt in data]
        modifier_keys = []
        normal_keys = []
        for key in all_keys:
            if key in keyboard.modifier_keys():
                modifier_keys.append(key)
            else:
                normal_keys.append(key)
        self._data.keys = modifier_keys + normal_keys
        self.changed.emit()
        super().actionChanged.emit()


model = MapToKeyboardModel
