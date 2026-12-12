# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Delta's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore

from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.profile import InputItemBindingModel


class AxisDeltaModel(ActionModel):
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
            + QtCore.QFile("core_plugins:axis_delta/AxisDeltaAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return "button"

    def _get_change_threshold(self) -> float:
        return self._data.change_threshold

    def _set_change_threshold(self, value: float) -> None:
        if self._data.change_threshold != value:
            self._data.change_threshold = value
            self.changed.emit()

    changeThreshold = QtCore.Property(
        float, fget=_get_change_threshold, fset=_set_change_threshold, notify=changed
    )


model = AxisDeltaModel
