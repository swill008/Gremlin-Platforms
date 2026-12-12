# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Change Mode's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
    List,
)

from PySide6 import QtCore

from action_plugins.change_mode import ChangeType
from gremlin import (
    error,
    shared_state,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class ChangeModeModel(ActionModel):
    modelChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:change_mode/ChangeModeAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_change_type(self) -> str:
        return self._data.change_type.name

    def _set_change_type(self, value: str) -> None:
        if value != self._data.change_type.name:
            self._data.change_type = ChangeType.lookup(value)
            self.modelChanged.emit()

    def _get_target_modes(self) -> List[str]:
        return self._data.target_modes

    def _set_target_modes(self, values: List[str]) -> None:
        if values != self._data.target_modes:
            self._data.target_modes = values
            self.modelChanged.emit()

    @QtCore.Slot()
    def addTargetMode(self) -> None:
        modes = self._data.target_modes
        modes.append(shared_state.current_profile.modes.first_mode)
        self._data.target_modes = modes
        self.modelChanged.emit()

    @QtCore.Slot(int)
    def deleteTargetMode(self, index: int) -> None:
        modes = self._data.target_modes
        if index >= len(modes):
            raise error.GremlinError(
                f"Attempting to remove mode at index {index} when only "
                f"{len(modes)} entries exist."
            )
        del modes[index]
        self._data.target_modes = modes
        self.modelChanged.emit()

    @QtCore.Slot(str, int)
    def setTargetMode(self, mode: str, index: int) -> None:
        modes = self._data.target_modes
        if index >= len(modes):
            raise error.GremlinError(
                f"Attempting to change the value of mode at index {index} "
                f"when only {len(modes)} entries exist."
            )
        if modes[index] != mode:
            modes[index] = mode
            self._data.target_modes = modes
            self.modelChanged.emit()

    changeType = QtCore.Property(
        str, fget=_get_change_type, fset=_set_change_type, notify=modelChanged
    )

    targetModes = QtCore.Property(
        list, fget=_get_target_modes, fset=_set_target_modes, notify=modelChanged
    )


model = ChangeModeModel
