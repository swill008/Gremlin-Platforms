# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Split Axis's editor (UI side; registered by gremlin.ui.action_models)."""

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


class SplitAxisModel(ActionModel):
    splitValueChanged = QtCore.Signal()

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
            + QtCore.QFile("core_plugins:split_axis/SplitAxisAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _get_split_value(self) -> float:
        return self._data.split_value

    def _set_split_value(self, value: float) -> None:
        if self._data.split_value != value:
            self._data.split_value = value
            self.splitValueChanged.emit()

    splitValue = QtCore.Property(
        float, fget=_get_split_value, fset=_set_split_value, notify=splitValueChanged
    )


model = SplitAxisModel
