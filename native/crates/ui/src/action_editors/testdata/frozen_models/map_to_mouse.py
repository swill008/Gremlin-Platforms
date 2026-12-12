# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Mouse's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
    List,
)

from PySide6 import QtCore

from action_plugins.map_to_mouse import MapToMouseMode
from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.types import (
    Event,
    MouseButton,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class MapToMouseModel(ActionModel):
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
            + QtCore.QFile("core_plugins:map_to_mouse/MapToMouseAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_mode(self) -> str:
        return self._data.mode.name

    def _set_mode(self, value: str) -> None:
        mode = MapToMouseMode.lookup(value)
        if mode != self._data.mode:
            self._data.mode = mode
            self.changed.emit()

    def _get_direction(self) -> int:
        return self._data.direction

    def _set_direction(self, value: int) -> None:
        if value != self._data.direction:
            self._data.direction = value
            self.changed.emit()

    def _get_min_speed(self) -> int:
        return self._data.min_speed

    def _set_min_speed(self, value: int) -> None:
        if value != self._data.min_speed:
            self._data.min_speed = value
            self.changed.emit()

    def _get_max_speed(self) -> int:
        return self._data.max_speed

    def _set_max_speed(self, value: int) -> None:
        if value != self._data.max_speed:
            self._data.max_speed = value
            self.changed.emit()

    def _get_time_to_max_speed(self) -> float:
        return self._data.time_to_max_speed

    def _set_time_to_max_speed(self, value: float) -> None:
        if value != self._data.time_to_max_speed:
            self._data.time_to_max_speed = value
            self.changed.emit()

    @QtCore.Property(str, notify=changed)
    def button(self) -> str:
        return MouseButton.to_string(self._data.button)

    @QtCore.Slot(list)
    def updateInputs(self, data: List[Event]) -> None:
        """Receives the events corresponding to mouse button presses.

        We only expect to receive a single button press and thus store the
        button identifier.

        Args:
            data: list of mouse button presses to store
        """
        # Esc held: the listener sends no inputs; keep the current button.
        if not data:
            return
        self._data.button = data[0].identifier
        self.changed.emit()

    mode = QtCore.Property(str, fget=_get_mode, fset=_set_mode, notify=changed)

    direction = QtCore.Property(
        int, fget=_get_direction, fset=_set_direction, notify=changed
    )

    minSpeed = QtCore.Property(
        int, fget=_get_min_speed, fset=_set_min_speed, notify=changed
    )

    maxSpeed = QtCore.Property(
        int, fget=_get_max_speed, fset=_set_max_speed, notify=changed
    )

    timeToMaxSpeed = QtCore.Property(
        float, fget=_get_time_to_max_speed, fset=_set_time_to_max_speed, notify=changed
    )


model = MapToMouseModel
