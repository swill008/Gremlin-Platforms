# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Pause and Resume's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore

from action_plugins.pause_resume import PauseResumeType
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class PauseResumeModel(ActionModel):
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
            + QtCore.QFile("core_plugins:pause_resume/PauseResumeAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_operation(self) -> str:
        return self._data.operation.name

    def _set_operation(self, value: str) -> None:
        operation_type = PauseResumeType.lookup(value)
        if operation_type != self._data.operation:
            self._data.operation = operation_type
            self.changed.emit()

    operation = QtCore.Property(
        str, fget=_get_operation, fset=_set_operation, notify=changed
    )


model = PauseResumeModel
