# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Run Command's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
)

from PySide6 import QtCore

from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class RunCommandModel(ActionModel):
    executableChanged = QtCore.Signal()
    argumentsChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:run_command/RunCommandAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_executable(self) -> str:
        return self._data.executable

    def _set_executable(self, value: str) -> None:
        if str(value) != self._data.executable:
            self._data.executable = str(value)
            self.executableChanged.emit()

    def _get_arguments(self) -> str:
        return self._data.arguments

    def _set_arguments(self, value: str) -> None:
        if str(value) != self._data.arguments:
            self._data.arguments = str(value)
            self.argumentsChanged.emit()

    executable = QtCore.Property(
        str,
        fget=_get_executable,
        fset=_set_executable,
        notify=executableChanged,
    )

    arguments = QtCore.Property(
        str,
        fget=_get_arguments,
        fset=_set_arguments,
        notify=argumentsChanged,
    )


model = RunCommandModel
